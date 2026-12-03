// The session's read-only view of the tree: a text, its line table and a listing are answered again only while the disk still looks as they did, and the walks over the whole tree are let go whenever a batch starts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use parking_lot::RwLock;

use super::super::registry;
use super::super::table::{Line, Table};

// A file past this size is not read: the one cap every reader of the tree shares.
pub(crate) const MAX_BYTES: u64 = 4 * 1024 * 1024;

// The texts and line tables kept between batches; past this the least recently asked for is let go, and its next reader takes the disk again. Sized to hold a whole workspace, so a session that reads its own project twice reads the disk once.
const HELD_BYTES: usize = 64 * 1024 * 1024;

// What one line of a table costs, so a table is counted against the budget with its text.
const LINE_BYTES: usize = std::mem::size_of::<Line>();

// One directory entry, already sorted.
#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) dir: bool,
}

// Every file under one root, by file stem: a language that names a file by name alone reads this.
pub(crate) struct Names {
    by_stem: HashMap<String, Vec<PathBuf>>,
}

impl Names {
    // Every file under the root whose stem is `stem`, in path order; a name no file carries answers empty.
    pub(crate) fn find(&self, stem: &str) -> &[PathBuf] {
        self.by_stem.get(stem).map(Vec::as_slice).unwrap_or(&[])
    }
}

// What the disk showed a text at, so a later look that differs takes the file again; `None` for a path that holds no readable text.
type Stamp = Option<(SystemTime, u64)>;

// One file as the cache holds it: what the disk showed, the text taken, the line table built from that text, and when it was last asked for.
struct One {
    stamp: Stamp,
    text: Option<Arc<String>>,
    table: Option<Arc<Table>>,
    at: u64,
}

// Every file held, with the bytes it costs and the clock that orders the asks.
#[derive(Default)]
struct Held {
    files: HashMap<PathBuf, One>,
    bytes: usize,
    clock: u64,
}

impl Held {
    // The text held at this path, when the disk still shows what it showed when the text was taken; the ask makes it the recent one.
    fn text(&mut self, path: &Path, stamp: Stamp) -> Option<Option<Arc<String>>> {
        self.clock += 1;
        let at = self.clock;
        let one = self.files.get_mut(path)?;
        if one.stamp != stamp {
            return None;
        }
        one.at = at;
        Some(one.text.clone())
    }

    // Take a path as the disk shows it now: whatever was held of it before no longer speaks for it.
    fn put(&mut self, path: &Path, stamp: Stamp, text: Option<Arc<String>>) {
        self.clock += 1;
        let one = One {
            stamp,
            text,
            table: None,
            at: self.clock,
        };
        let gone = self.files.get(path).map_or(0, size);
        self.bytes = self.bytes.saturating_sub(gone) + size(&one);
        self.files.insert(path.to_path_buf(), one);
        self.fit();
    }

    // The line table held for this very text; a different text at the same path is a different table.
    fn table(&mut self, path: &Path, text: &Arc<String>) -> Option<Arc<Table>> {
        self.clock += 1;
        let at = self.clock;
        let one = self.files.get_mut(path)?;
        if !one
            .text
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, text))
        {
            return None;
        }
        one.at = at;
        one.table.clone()
    }

    // Hold a line table beside the very text it was built from; a path holding another text is no home for it.
    fn hold(&mut self, path: &Path, text: &Arc<String>, table: Arc<Table>) {
        let weight = text.lines().count() * LINE_BYTES;
        let added = {
            let Some(one) = self.files.get_mut(path) else {
                return;
            };
            if !one
                .text
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, text))
            {
                return;
            }
            let added = one.table.is_none();
            one.table = Some(table);
            added
        };
        if added {
            self.bytes += weight;
            self.fit();
        }
    }

    // Let one path go.
    fn forget(&mut self, path: &Path) {
        if let Some(gone) = self.files.remove(path) {
            self.bytes = self.bytes.saturating_sub(size(&gone));
        }
    }

    // Let every file go.
    fn clear(&mut self) {
        self.files.clear();
        self.bytes = 0;
    }

    // Past the budget, the files asked for longest ago go whole, their tables with them; the newest stays, so a file larger than the budget still answers.
    fn fit(&mut self) {
        while self.bytes > HELD_BYTES && self.files.len() > 1 {
            let Some(oldest) = self
                .files
                .iter()
                .min_by_key(|(_, one)| one.at)
                .map(|(path, _)| path.clone())
            else {
                return;
            };
            self.forget(&oldest);
        }
    }
}

// The bytes one file costs: its text, plus a line of table for every line of that text once a table stands.
fn size(one: &One) -> usize {
    let Some(text) = &one.text else {
        return 0;
    };
    match one.table {
        Some(_) => text.len() + text.lines().count() * LINE_BYTES,
        None => text.len(),
    }
}

// The only door to the disk the machine and the languages share, shared by every reader of one session and safe across the threads `grep` reads on. It never writes.
pub(crate) struct Loader {
    // Every text and line table the session holds, within its budget.
    held: RwLock<Held>,
    // Every directory listed, junk skipped, with the directory's own write time.
    dirs: RwLock<HashMap<PathBuf, (Option<SystemTime>, Arc<[Entry]>)>>,
    // Every directory listed with junk included, for a listing.
    all: RwLock<HashMap<PathBuf, (Option<SystemTime>, Arc<[Entry]>)>>,
    // One name index per root walked.
    names: RwLock<HashMap<PathBuf, Arc<Names>>>,
    // The source trees each workspace root answered.
    trees: RwLock<HashMap<PathBuf, Arc<[PathBuf]>>>,
    // Every directory's readable files, whole under it, as one walk found them.
    files: RwLock<HashMap<PathBuf, Arc<[PathBuf]>>>,
    // What one path is, taken once per batch; a path holding nothing is not held.
    kinds: RwLock<HashMap<PathBuf, Entry>>,
}

impl Loader {
    pub(crate) fn new() -> Self {
        Loader {
            held: RwLock::new(Held::default()),
            dirs: RwLock::new(HashMap::new()),
            all: RwLock::new(HashMap::new()),
            names: RwLock::new(HashMap::new()),
            trees: RwLock::new(HashMap::new()),
            files: RwLock::new(HashMap::new()),
            kinds: RwLock::new(HashMap::new()),
        }
    }

    // One file's text, held once and answered again only while the file still stands as it was.
    pub(crate) fn read(&self, path: &Path) -> Option<Arc<String>> {
        let now = stamp(path);
        if let Some(held) = self.held.write().text(path, now) {
            return held;
        }
        let text = text(path).map(Arc::new);
        self.held.write().put(path, now, text.clone());
        text
    }

    // One directory's entries, junk skipped, directories first, names case-insensitive.
    pub(crate) fn entries(&self, dir: &Path) -> Arc<[Entry]> {
        let now = written_at(dir);
        if let Some((held, listed)) = self.dirs.read().get(dir)
            && *held == now
        {
            return Arc::clone(listed);
        }
        let listed: Arc<[Entry]> = Arc::from(entries(dir));
        self.dirs
            .write()
            .insert(dir.to_path_buf(), (now, Arc::clone(&listed)));
        listed
    }

    // The files under `root` by stem, walked once for this batch.
    pub(crate) fn named(&self, root: &Path) -> Arc<Names> {
        if let Some(held) = self.names.read().get(root).cloned() {
            return held;
        }
        let mut by_stem: HashMap<String, Vec<PathBuf>> = HashMap::new();
        self.gather(root, &mut by_stem);
        let built = Arc::new(Names { by_stem });
        self.names
            .write()
            .insert(root.to_path_buf(), Arc::clone(&built));
        built
    }

    fn gather(&self, dir: &Path, into: &mut HashMap<String, Vec<PathBuf>>) {
        for entry in self.entries(dir).iter() {
            if entry.dir {
                self.gather(&entry.path, into);
                continue;
            }
            if let Some(stem) = entry.path.file_stem() {
                into.entry(stem.to_string_lossy().into_owned())
                    .or_default()
                    .push(entry.path.clone());
            }
        }
    }

    // One directory's entries for a listing: every name, junk included.
    pub(crate) fn all(&self, dir: &Path) -> Arc<[Entry]> {
        let now = written_at(dir);
        if let Some((held, listed)) = self.all.read().get(dir)
            && *held == now
        {
            return Arc::clone(listed);
        }
        let listed: Arc<[Entry]> = Arc::from(entries_all(dir));
        self.all
            .write()
            .insert(dir.to_path_buf(), (now, Arc::clone(&listed)));
        listed
    }

    // The source trees one workspace holds, found once for this batch.
    pub(crate) fn trees(&self, workspace: &Path) -> Arc<[PathBuf]> {
        if let Some(held) = self.trees.read().get(workspace).cloned() {
            return held;
        }
        let found: Arc<[PathBuf]> = Arc::from(registry::trees(workspace, self));
        self.trees
            .write()
            .insert(workspace.to_path_buf(), Arc::clone(&found));
        found
    }

    // Every readable file under one directory, walked once for this batch.
    pub(crate) fn files(&self, dir: &Path) -> Arc<[PathBuf]> {
        if let Some(held) = self.files.read().get(dir).cloned() {
            return held;
        }
        let found: Arc<[PathBuf]> = Arc::from(registry::files(dir, self));
        self.files
            .write()
            .insert(dir.to_path_buf(), Arc::clone(&found));
        found
    }

    // What one path is: a file, a directory, or neither when it holds nothing. Taken once per batch, and forgotten when the batch puts the path on disk.
    pub(crate) fn entry(&self, path: &Path) -> Option<Entry> {
        if let Some(held) = self.kinds.read().get(path) {
            return Some(held.clone());
        }
        let found = scan_entry(path);
        if let Some(entry) = &found {
            self.kinds.write().insert(path.to_path_buf(), entry.clone());
        }
        found
    }

    // Whether one path is a regular file.
    pub(crate) fn is_file(&self, path: &Path) -> bool {
        self.entry(path).is_some_and(|entry| !entry.dir)
    }

    // Whether one path is a directory.
    pub(crate) fn is_dir(&self, path: &Path) -> bool {
        self.entry(path).is_some_and(|entry| entry.dir)
    }

    // One file's line table, built once from the very text it is asked about; a different text at the same path is a different table.
    pub(crate) fn table(&self, path: &Path, text: &Arc<String>) -> Arc<Table> {
        if let Some(held) = self.held.write().table(path, text) {
            return held;
        }
        let built = Arc::new(registry::table(path, text));
        self.held.write().hold(path, text, Arc::clone(&built));
        built
    }

    // A path this batch put on disk: what was read of it before the write no longer speaks for it, nor does anything a walk of the tree above it answered. The stamps catch a write from outside the tools; this catches the one a stamp can miss, a file of the same size rewritten inside the same tick.
    pub(crate) fn forget(&self, path: &Path) {
        self.held.write().forget(path);
        self.kinds.write().remove(path);
        if let Some(dir) = path.parent() {
            self.dirs.write().remove(dir);
            self.all.write().remove(dir);
        }
        self.files.write().retain(|dir, _| !path.starts_with(dir));
        self.trees.write().retain(|root, _| !path.starts_with(root));
        self.names.write().retain(|root, _| !path.starts_with(root));
    }

    // A batch starts: every walk over the whole tree is let go, since nothing tells it what the tree became while no tool was running; the texts, tables and listings stay, since the disk itself says when they no longer stand.
    pub(crate) fn begin(&self) {
        self.kinds.write().clear();
        self.files.write().clear();
        self.trees.write().clear();
        self.names.write().clear();
    }

    // A shell may have changed the tree anywhere: everything read is let go, and the next reader takes the disk as it then stands.
    pub(crate) fn clear(&self) {
        self.held.write().clear();
        self.dirs.write().clear();
        self.all.write().clear();
        self.names.write().clear();
        self.trees.write().clear();
        self.files.write().clear();
        self.kinds.write().clear();
    }
}

impl Default for Loader {
    fn default() -> Self {
        Loader::new()
    }
}

// What the disk shows a text at, without reading it; `None` for a path that holds no readable text.
fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    Some((meta.modified().ok()?, meta.len()))
}

// When a directory's own entries last changed: a name added, removed or renamed.
fn written_at(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir).ok()?.modified().ok()
}

// What one path is, straight from the disk: a file or a directory; `None` when nothing sits there. Blocking: one metadata call.
fn scan_entry(path: &Path) -> Option<Entry> {
    let meta = std::fs::metadata(path).ok()?;
    Some(Entry {
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.to_path_buf(),
        dir: meta.is_dir(),
    })
}

// One file's text, capped: the only way the tree hands out a whole file. Blocking: one whole file up to MAX_BYTES.
pub(crate) fn text(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

// One directory's entries for a walk: junk skipped, directories first, names case-insensitive.
pub(crate) fn entries(dir: &Path) -> Vec<Entry> {
    entries_where(dir, false)
}

// One directory's entries for a listing: every name, junk included.
pub(crate) fn entries_all(dir: &Path) -> Vec<Entry> {
    entries_where(dir, true)
}

fn entries_where(dir: &Path, all: bool) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Entry> = read
        .filter_map(std::result::Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !all && junk(&name) {
                return None;
            }
            let dir = entry.file_type().ok()?.is_dir();
            Some(Entry {
                name,
                path: entry.path(),
                dir,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.dir
            .cmp(&a.dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

// A name no reader opens: a build output, a dependency tree, or anything hidden.
pub(crate) fn junk(name: &str) -> bool {
    matches!(name, "target" | "node_modules") || name.starts_with('.')
}
