// The syntax palettes a new machine starts from: one file per theme, written beside `config.yaml`.

use std::path::Path;

use include_dir::{Dir, include_dir};

// The folder under the global config root the palette files sit in.
pub const THEMES_SUBDIR: &str = "themes";

// The palette the key names until the user picks another.
pub const DEFAULT: &str = "titanium";

static PALETTES: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/src/server/config/themes");

// Every built-in palette, written where no file of that name stands: a file already there is the user's, and a write that fails leaves the compiled copy in force.
pub fn install(root: &Path) -> anyhow::Result<()> {
    let dir = root.join(THEMES_SUBDIR);
    std::fs::create_dir_all(&dir)?;
    for file in PALETTES.files() {
        let path = dir.join(file.path());
        if path.exists() {
            continue;
        }
        if let Some(body) = file.contents_utf8() {
            std::fs::write(&path, body)?;
            println!("mypi: wrote {}", path.display());
        }
    }
    Ok(())
}

// The file a configured value names: a bare name is a file under the themes folder, anything else is a path of its own.
pub fn locate(root: &Path, name: &str) -> std::path::PathBuf {
    if name.is_empty() || name.contains(['/', '\\']) {
        return Path::new(name).to_path_buf();
    }
    let bare = name.strip_suffix(".json").unwrap_or(name);
    root.join(THEMES_SUBDIR).join(format!("{bare}.json"))
}
