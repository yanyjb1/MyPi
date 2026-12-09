// The syntax palettes a new machine starts from: one file per theme, thrown out by the built-in tree.

use std::path::Path;

// The folder under the global config root the palette files sit in.
pub const THEMES_SUBDIR: &str = "themes";

// The palette the key names until the user picks another.
pub const DEFAULT: &str = "titanium";

// The file a configured value names: a bare name is a file under the themes folder, anything else is a path of its own.
pub fn locate(root: &Path, name: &str) -> std::path::PathBuf {
    if name.is_empty() || name.contains(['/', '\\']) {
        return Path::new(name).to_path_buf();
    }
    let bare = name.strip_suffix(".json").unwrap_or(name);
    root.join(THEMES_SUBDIR).join(format!("{bare}.json"))
}
