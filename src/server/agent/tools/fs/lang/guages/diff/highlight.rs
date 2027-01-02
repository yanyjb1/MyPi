// The Diff / Patch staining: file headers, hunk headers, added lines, removed lines, and metadata.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Highlight, Ink, Stained, stain_line};

// Where the registry finds this language's stains.
pub(crate) static HIGHLIGHT: Highlight = Highlight { scan, runs: None };

fn scan(text: &str, _path: &Path) -> Vec<Stained> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let n = raw.chars().count();
        if n == 0 {
            continue;
        }
        let line = idx + 1;
        let marks = if raw.starts_with("diff --git ") || raw.starts_with("diff -") {
            vec![(0, n, Ink::Keyword)]
        } else if raw.starts_with("+++ ") || raw.starts_with("--- ") {
            vec![(0, n, Ink::Type)]
        } else if raw.starts_with("@@ ") {
            if let Some(end_byte) = raw[3..].find(" @@") {
                let end_char = raw[..3 + end_byte + 3].chars().count();
                let mut m = vec![(0, end_char, Ink::Function)];
                if end_char < n {
                    m.push((end_char, n, Ink::Comment));
                }
                m
            } else {
                vec![(0, n, Ink::Function)]
            }
        } else if raw.starts_with('+') {
            vec![(0, n, Ink::String)]
        } else if raw.starts_with('-') {
            vec![(0, n, Ink::Operator)]
        } else if raw.starts_with("index ")
            || raw.starts_with("new file mode")
            || raw.starts_with("deleted file mode")
            || raw.starts_with("old mode")
            || raw.starts_with("new mode")
            || raw.starts_with("similarity index")
            || raw.starts_with("rename from")
            || raw.starts_with("rename to")
            || raw.starts_with("Binary files")
            || raw.starts_with("\\ No newline")
        {
            vec![(0, n, Ink::Comment)]
        } else {
            continue;
        };
        out.extend(stain_line(line, raw, marks));
    }
    out
}
