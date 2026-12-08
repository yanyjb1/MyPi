// The web's own outline: the kind a file's suffix names picks the sorter under this folder.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Line, Table};

pub(crate) mod css;
pub(crate) mod html;
pub(crate) mod js;

// One file's line table, by the kind its own suffix names.
pub(crate) fn table(path: &Path, text: &str) -> Table {
    match kind(path) {
        Some("css") => css::table(text),
        Some("js") => js::table(text),
        _ => html::table(text),
    }
}

// The kind of piece this line opens, in the file's own words.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    line.label.as_deref()
}

// Which of the three kinds this path is: `css`, `js`, or a page.
pub(super) fn kind(path: &Path) -> Option<&'static str> {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "css" => Some("css"),
        "js" | "mjs" => Some("js"),
        "html" | "htm" => Some("html"),
        _ => None,
    }
}
