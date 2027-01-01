// Directory listings: one level per directory, with modification stamps on files.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Result, bail};

use crate::platform::time;
use crate::server::agent::tools::fs::lang;
use crate::server::agent::tools::fs::lang::graph::Loader;
use crate::server::agent::tools::fs::lang::graph::loader::MAX_BYTES;
use crate::server::agent::tools::fs::lang::graph::view::plural;
use crate::server::agent::tools::workspace::canonicalize_lenient;

// Direct files at or past this count fold into counts.
const FOLD_AT: usize = 10;

// One directory's listing, as its own counts and its body. A root lists its own entries, then every directory its source tree goes on into.
pub(crate) fn listing(path: &Path, cwd: &Path, loader: &Loader) -> Result<(String, String)> {
    let target = canonicalize_lenient(path);
    let root = lang::root(cwd, &target);
    let mut list = List::new();
    if target == root {
        // The root's own level, then a section per directory the tree goes on into.
        let sections: Vec<PathBuf> = loader
            .entries(&root)
            .iter()
            .filter(|entry| entry.dir && lang::within(&root, &entry.path, loader))
            .map(|entry| entry.path.clone())
            .collect();
        let skip = sections.first().cloned();
        fill(&mut list, &root, 1, false, skip.as_deref(), loader);
        for tree in &sections {
            if !list.out.is_empty() {
                list.out.push('\n');
            }
            let name = tree
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            list.line(&format!("{name}/  {}", counts(tree, loader)));
            fill(&mut list, tree, 1, true, None, loader);
        }
        return Ok((counts(&root, loader), list.finish()));
    }
    if !lang::within(&root, &target, loader) {
        bail!("`read` lists a directory inside the source tree only");
    }
    fill(&mut list, &target, 1, true, None, loader);
    Ok((counts(&target, loader), list.finish()))
}

// The listing being built: one line per entry, and folding at each level as its own budget.
struct List {
    out: String,
}

impl List {
    fn new() -> Self {
        List { out: String::new() }
    }

    fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn finish(self) -> String {
        self.out
    }
}

// One level: files carry their size and their stamp, directories their entry counts.
fn fill(
    list: &mut List,
    dir: &Path,
    depth: usize,
    expand: bool,
    skip: Option<&Path>,
    loader: &Loader,
) {
    let pad = "  ".repeat(depth);
    for row in level(dir, skip, loader) {
        if !row.dir {
            list.line(&format!("{pad}{}  {}", row.label(), row.size));
        } else if expand {
            expand_one(list, &row, depth, loader);
        } else {
            list.line(&format!(
                "{pad}{}/  {}",
                row.name,
                counts(&row.path, loader)
            ));
        }
    }
}

// A child directory, one level deep: few files are listed, many are counted.
fn expand_one(list: &mut List, dir: &Entry, depth: usize, loader: &Loader) {
    let rows = level(&dir.path, None, loader);
    let files: Vec<&Entry> = rows.iter().filter(|row| !row.dir).collect();
    let dirs: Vec<&Entry> = rows.iter().filter(|row| row.dir).collect();
    let pad = "  ".repeat(depth);
    let folded = files.len() >= FOLD_AT;
    list.line(&format!(
        "{pad}{}/  {} files, {} dirs",
        dir.name,
        files.len(),
        dirs.len()
    ));
    if folded {
        return;
    }
    let inner = "  ".repeat(depth + 1);
    for file in files {
        list.line(&format!("{inner}{}  {}", file.label(), file.size));
    }
    for child in dirs {
        list.line(&format!(
            "{inner}{}/  {}",
            child.name,
            counts(&child.path, loader)
        ));
    }
}

fn level(dir: &Path, skip: Option<&Path>, loader: &Loader) -> Vec<Entry> {
    loader
        .all(dir)
        .iter()
        .filter(|entry| skip.is_none_or(|skip| skip != entry.path.as_path()))
        .map(|entry| row(entry.name.clone(), entry.path.clone(), entry.dir, loader))
        .collect()
}

// One entry: what it is, how big, and when it was last written.
struct Entry {
    name: String,
    path: PathBuf,
    dir: bool,
    at: Option<SystemTime>,
    size: String,
}

impl Entry {
    fn label(&self) -> String {
        match self.at {
            Some(at) => format!("{}  {}", time::stamp_at(at), self.name),
            None => self.name.clone(),
        }
    }
}

fn row(name: String, path: PathBuf, dir: bool, loader: &Loader) -> Entry {
    if dir {
        return Entry {
            name,
            path,
            dir,
            at: None,
            size: String::new(),
        };
    }
    let (at, size) = facts(&path, loader);
    Entry {
        name,
        path,
        dir,
        at,
        size,
    }
}

// A file's stamp and its line count, read in 8 KiB blocks so a wide level never holds a whole file per name. A raised stop ends the scan, so a stopped listing stops here.
#[allow(clippy::naive_bytecount)]
fn facts(path: &Path, loader: &Loader) -> (Option<SystemTime>, String) {
    use std::io::Read as _;

    let Ok(meta) = std::fs::metadata(path) else {
        return (None, "unknown".to_string());
    };
    let at = meta.modified().ok();
    if meta.len() > MAX_BYTES {
        return (at, "large".to_string());
    }
    let Ok(file) = std::fs::File::open(path) else {
        return (at, "unknown".to_string());
    };
    let mut reader = std::io::BufReader::new(file);
    let mut buf = [0u8; 8192];
    let mut newlines = 0usize;
    let mut last = 0u8;
    let mut seen = 0usize;
    loop {
        if loader.stopped() {
            return (at, "unknown".to_string());
        }
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                newlines += buf[..n].iter().filter(|byte| **byte == b'\n').count();
                last = buf[n - 1];
                seen += n;
            }
            Err(_) => return (at, "unknown".to_string()),
        }
    }
    if seen == 0 {
        return (at, "0 lines".to_string());
    }
    let lines = if last == b'\n' {
        newlines
    } else {
        newlines + 1
    };
    (at, format!("{lines} lines"))
}

fn counts(dir: &Path, loader: &Loader) -> String {
    let kids = loader.all(dir);
    let files = kids.iter().filter(|kid| !kid.dir).count();
    let dirs = kids.len() - files;
    format!("{}, {}", plural(files, "file"), plural(dirs, "dir"))
}
