// One batch's read-only view of the tree: a text, its line table and a listing answer again only while the disk still looks as they did, and everything read is let go when the batch ends.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;

use super::super::registry;
use super::super::table::Table;
use crate::platform::stop::Stop;
use crate::server::agent::tools::secrets;
use crate::server::agent::tools::workspace::canonicalize_lenient;

// A file past this size is not read: the one cap every reader of the tree shares.
pub(crate) const MAX_BYTES: u64 = 4 * 1024 * 1024;

// Maximum total bytes of file text retained in one batch's cache; reads past this still succeed and evict older entries.
const MAX_HELD_BYTES: usize = 16 * 1024 * 1024;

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

// One file as the cache holds it: what the disk showed, the text taken, and the line table built from that text.
struct One {
    stamp: Stamp,
    text: Option<Arc<String>>,
    table: Option<Arc<Table>>,
}

// Every file held this batch, by path, bounded by total text bytes in FIFO order.
#[derive(Default)]
struct Held {
    files: HashMap<PathBuf, One>,
    order: VecDeque<PathBuf>,
    bytes: usize,
}

impl Held {
    // The text held at this path, when the disk still shows what it showed when the text was taken.
    fn text(&self, path: &Path, stamp: Stamp) -> Option<Option<Arc<String>>> {
        let one = self.files.get(path)?;
        if one.stamp != stamp {
            return None;
        }
        Some(one.text.clone())
    }

    // Take a path as the disk shows it now: whatever was held of it before no longer speaks for it.
    fn put(&mut self, path: &Path, stamp: Stamp, text: Option<Arc<String>>) {
        let added = text.as_ref().map_or(0, |t| t.len());
        if let Some(prev) = self.files.remove(path) {
            self.bytes = self
                .bytes
                .saturating_sub(prev.text.as_ref().map_or(0, |t| t.len()));
            self.order.retain(|p| p != path);
        }
        while self.bytes + added > MAX_HELD_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.files.remove(&oldest) {
                self.bytes = self
                    .bytes
                    .saturating_sub(evicted.text.as_ref().map_or(0, |t| t.len()));
            }
        }
        let key = path.to_path_buf();
        self.files.insert(
            key.clone(),
            One {
                stamp,
                text,
                table: None,
            },
        );
        self.order.push_back(key);
        self.bytes += added;
    }

    // The line table held for this very text; a different text at the same path is a different table.
    fn table(&self, path: &Path, text: &Arc<String>) -> Option<Arc<Table>> {
        let one = self.files.get(path)?;
        if !one
            .text
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, text))
        {
            return None;
        }
        one.table.clone()
    }

    // Hold a line table beside the very text it was built from; a path holding another text is no home for it.
    fn hold(&mut self, path: &Path, text: &Arc<String>, table: Arc<Table>) {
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
        one.table = Some(table);
    }

    // Let one path go.
    fn forget(&mut self, path: &Path) {
        if let Some(old) = self.files.remove(path) {
            self.bytes = self
                .bytes
                .saturating_sub(old.text.as_ref().map_or(0, |t| t.len()));
            self.order.retain(|p| p != path);
        }
    }
}

type DirCache = HashMap<PathBuf, (Option<SystemTime>, Arc<[Entry]>)>;

// The batch-wide cache every loader clone shares: the disk's answers, held once and reached through an `Arc`.
struct SharedCache {
    // The turn's stop, shared with the batch: once raised, every door below answers nothing rather than walking the disk.
    stop: Arc<Stop>,
    // Every text and line table this batch holds.
    held: RwLock<Held>,
    // Every directory listed, junk skipped, with the directory's own write time.
    dirs: RwLock<DirCache>,
    // Every directory listed with junk included, for a listing.
    all: RwLock<DirCache>,
    // One name index per root walked.
    names: RwLock<HashMap<PathBuf, Arc<Names>>>,
    // Every directory's readable files, whole under it, as one walk found them.
    files: RwLock<HashMap<PathBuf, Arc<[PathBuf]>>>,
    // What one path is, taken once per batch; a path holding nothing is not held.
    kinds: RwLock<HashMap<PathBuf, Entry>>,
}

// The only door to the disk the machine and the languages share, shared by every reader of one batch and safe across the threads `grep` reads on. It never writes.
#[derive(Clone)]
pub(crate) struct Loader {
    // The batch's cache, shared by every clone of this loader.
    cache: Arc<SharedCache>,
    // One path whose text is pinned to a slice: a read of it answers this text, not the disk.
    pinned: Option<(PathBuf, Arc<String>)>,
}

impl Loader {
    // A loader no turn will ever stop: the language helpers that read a file of their own have no batch behind them.
    pub(crate) fn new() -> Self {
        Self::with_stop(Stop::new())
    }

    // One batch's loader under the session's stop: a raised stop ends a walk of a large tree where it stands.
    pub(crate) fn with_stop(stop: Arc<Stop>) -> Self {
        Loader {
            cache: Arc::new(SharedCache {
                stop,
                held: RwLock::new(Held::default()),
                dirs: RwLock::new(HashMap::new()),
                all: RwLock::new(HashMap::new()),
                names: RwLock::new(HashMap::new()),
                files: RwLock::new(HashMap::new()),
                kinds: RwLock::new(HashMap::new()),
            }),
            pinned: None,
        }
    }

    // A view of this loader that answers `text` for `path` alone, over the very same cache.
    pub(crate) fn pin(&self, path: &Path, text: Arc<String>) -> Loader {
        Loader {
            cache: Arc::clone(&self.cache),
            pinned: Some((canonicalize_lenient(path), text)),
        }
    }

    // Whether the turn's stop has been raised.
    pub(crate) fn stopped(&self) -> bool {
        self.cache.stop.is_stopped()
    }

    // One file's text: a pinned slice answers at once; anything else is held once and answered again only while the file still stands as it was.
    pub(crate) fn read(&self, path: &Path) -> Option<Arc<String>> {
        if secrets::hidden(path) {
            return None;
        }
        if let Some((pinned, text)) = &self.pinned
            && canonicalize_lenient(path) == *pinned
        {
            return Some(Arc::clone(text));
        }
        if self.stopped() {
            return None;
        }
        let now = stamp(path);
        if let Some(held) = self
            .cache
            .held
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .text(path, now)
        {
            return held;
        }
        let text = text(path).map(Arc::new);
        self.cache
            .held
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .put(path, now, text.clone());
        text
    }

    // One directory's entries, junk skipped, directories first, names case-insensitive.
    pub(crate) fn entries(&self, dir: &Path) -> Arc<[Entry]> {
        self.cached_dir(dir, &self.cache.dirs, entries)
    }

    fn cached_dir(
        &self,
        dir: &Path,
        slot: &RwLock<DirCache>,
        list: fn(&Path) -> Vec<Entry>,
    ) -> Arc<[Entry]> {
        if self.stopped() {
            return Arc::from(Vec::new());
        }
        let now = written_at(dir);
        if let Some((held, listed)) = slot.read().unwrap_or_else(|e| e.into_inner()).get(dir)
            && *held == now
        {
            return Arc::clone(listed);
        }
        let listed: Arc<[Entry]> = Arc::from(list(dir));
        slot.write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(dir.to_path_buf(), (now, Arc::clone(&listed)));
        listed
    }

    // The files under `root` by stem, walked once for this batch.
    pub(crate) fn named(&self, root: &Path) -> Arc<Names> {
        if let Some(held) = self
            .cache
            .names
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(root)
            .cloned()
        {
            return held;
        }
        let mut by_stem: HashMap<String, Vec<PathBuf>> = HashMap::new();
        self.gather(root, &mut by_stem);
        let built = Arc::new(Names { by_stem });
        self.cache
            .names
            .write()
            .unwrap_or_else(|e| e.into_inner())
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
        self.cached_dir(dir, &self.cache.all, entries_all)
    }

    // Every readable file under one directory, walked once for this batch.
    pub(crate) fn files(&self, dir: &Path) -> Arc<[PathBuf]> {
        if self.stopped() {
            return Arc::from(Vec::new());
        }
        if let Some(held) = self
            .cache
            .files
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(dir)
            .cloned()
        {
            return held;
        }
        let found: Arc<[PathBuf]> = Arc::from(registry::files(dir, self));
        self.cache
            .files
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(dir.to_path_buf(), Arc::clone(&found));
        found
    }

    // What one path is: a file, a directory, or neither when it holds nothing. Taken once per batch, and forgotten when the batch puts the path on disk.
    pub(crate) fn entry(&self, path: &Path) -> Option<Entry> {
        if self.stopped() {
            return None;
        }
        if let Some(held) = self
            .cache
            .kinds
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
        {
            return Some(held.clone());
        }
        let found = scan_entry(path);
        if let Some(entry) = &found {
            self.cache
                .kinds
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .insert(path.to_path_buf(), entry.clone());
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
        if let Some(held) = self
            .cache
            .held
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .table(path, text)
        {
            return held;
        }
        let built = Arc::new(registry::table(path, text));
        self.cache
            .held
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .hold(path, text, Arc::clone(&built));
        built
    }

    // A path this batch put on disk: what was read of it before the write no longer speaks for it, nor does anything a walk of the tree above it answered. The stamps catch a write from outside the tools; this catches the one a stamp can miss, a file of the same size rewritten inside the same tick.
    pub(crate) fn forget(&self, path: &Path) {
        self.cache
            .held
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .forget(path);
        self.cache
            .kinds
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(path);
        if let Some(dir) = path.parent() {
            self.cache
                .dirs
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .remove(dir);
            self.cache
                .all
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .remove(dir);
        }
        self.cache
            .files
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|dir, _| !path.starts_with(dir));
        self.cache
            .names
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|root, _| !path.starts_with(root));
    }

    // A shell may have changed the tree anywhere: everything read is let go, and the next reader takes the disk as it then stands.
    pub(crate) fn clear(&self) {
        *self.cache.held.write().unwrap_or_else(|e| e.into_inner()) = Held::default();
        *self.cache.dirs.write().unwrap_or_else(|e| e.into_inner()) = HashMap::new();
        *self.cache.all.write().unwrap_or_else(|e| e.into_inner()) = HashMap::new();
        *self.cache.names.write().unwrap_or_else(|e| e.into_inner()) = HashMap::new();
        *self.cache.files.write().unwrap_or_else(|e| e.into_inner()) = HashMap::new();
        *self.cache.kinds.write().unwrap_or_else(|e| e.into_inner()) = HashMap::new();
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
    if !meta.is_dir() && secrets::hidden(path) {
        return None;
    }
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
    if secrets::hidden(path) {
        return None;
    }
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
            let path = entry.path();
            if !dir && secrets::hidden(&path) {
                return None;
            }
            Some(Entry { name, path, dir })
        })
        .collect();
    out.sort_by(|a, b| {
        b.dir
            .cmp(&a.dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

// A name no reader opens: a build output, a dependency tree, a language cache, or a tool's state. Every other name, a leading dot included, is judged by the one rule a directory is judged by.
const JUNK: &[&str] = &[
    "target",
    "node_modules",
    "bower_components",
    "vendor",
    "dist",
    "out",
    "__pycache__",
    ".git",
    ".hg",
    ".svn",
    ".venv",
    ".tox",
    ".cache",
    ".npm",
    ".pnpm-store",
    ".yarn",
    ".gradle",
    ".m2",
    ".sass-cache",
    ".next",
    ".nuxt",
    ".parcel-cache",
    ".turbo",
];

// Whether a name is one no reader opens.
pub(crate) fn junk(name: &str) -> bool {
    JUNK.contains(&name)
}
