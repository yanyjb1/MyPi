// The built-in tree: every file a new machine starts from, compiled in and thrown out beside `config.yaml`.

use std::path::{Path, PathBuf};

use include_dir::{Dir, File, include_dir};

use super::paths;

// The one tree; its shape is the global config root's shape.
static TREE: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/src/server/config/builtin");

// Write every file the root misses, and stop the start on a write that fails: a root half seeded is a root nobody can reason about. `skip` answers true for a file the user already holds somewhere else.
pub fn install(root: &Path, skip: impl Fn(&Path) -> bool) -> anyhow::Result<()> {
    let mut landings = Vec::new();
    land(&TREE, Path::new(""), &mut landings);
    let mut wrote = 0usize;
    for (inside, file) in landings {
        if skip(&inside) {
            continue;
        }
        let path = root.join(&inside);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, file.contents())?;
        wrote += 1;
    }
    if wrote > 0 {
        println!("mypi: seeded {wrote} files under {}", root.display());
    }
    Ok(())
}

// Every file under one folder, with the path it lands on in the root: the walk spells that path itself, because a file's own path is the crate's business and this build's business is where it lands.
fn land(dir: &'static Dir<'static>, at: &Path, out: &mut Vec<(PathBuf, &'static File<'static>)>) {
    for file in dir.files() {
        out.push((at.join(name_of(file.path())), file));
    }
    for sub in dir.dirs() {
        land(sub, &at.join(name_of(sub.path())), out);
    }
}

// A tree entry's own name: the one part of its path this build reads, so neither a separator nor a prefix can change where a file goes.
fn name_of(path: &Path) -> &Path {
    match path.file_name() {
        Some(name) => Path::new(name),
        None => Path::new(""),
    }
}

// One compiled file by its path inside the tree, without the newline an editor adds.
pub fn read(name: &str) -> Option<&'static str> {
    let file = find(&TREE, Path::new(""), Path::new(name))?;
    let text = file.contents_utf8()?;
    Some(text.strip_suffix('\n').unwrap_or(text))
}

fn find(dir: &'static Dir<'static>, at: &Path, want: &Path) -> Option<&'static File<'static>> {
    for file in dir.files() {
        if at.join(name_of(file.path())).as_path() == want {
            return Some(file);
        }
    }
    for sub in dir.dirs() {
        let at = at.join(name_of(sub.path()));
        if want.starts_with(&at)
            && let Some(found) = find(sub, &at, want)
        {
            return Some(found);
        }
    }
    None
}

// The names of the profile folders the tree carries.
pub fn profiles() -> impl Iterator<Item = &'static str> {
    TREE.dirs()
        .filter(|dir| name_of(dir.path()) == Path::new(paths::PROFILES_SUBDIR))
        .flat_map(|dir| dir.dirs())
        .filter_map(|dir| name_of(dir.path()).to_str())
}
