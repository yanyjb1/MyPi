// Fold markers for large pastes: a big paste becomes one atomic marker, expanded to a fenced block on submit.

use std::collections::HashMap;

// Fold above this line count.
pub const MAX_LINES: usize = 10;
// Also fold when the character count exceeds this, for one-line blobs.
pub const MAX_CHARS: usize = 1000;

// The marker's fixed prefix.
const PREFIX: &str = "[paste #";

// Position of a folded marker within the character sequence; `end` is exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marker {
    pub id: u64,
    pub start: usize,
    pub end: usize,
}

impl Marker {}

// The store of folded originals: append-only, so a marker can never dangle after an undo.
#[derive(Debug, Clone, Default)]
pub struct PasteStore {
    entries: HashMap<u64, String>,
    // Next number, monotonic; reusing numbers would break the store's invariant.
    next_id: u64,
}

impl PasteStore {
    pub fn new() -> Self {
        Self::default()
    }

    // Store an original and return its number.
    pub fn add(&mut self, text: String) -> u64 {
        self.next_id += 1;
        self.entries.insert(self.next_id, text);
        self.next_id
    }

    pub fn get(&self, id: u64) -> Option<&str> {
        self.entries.get(&id).map(|s| s.as_str())
    }

    // Clear everything after submission; the counter resets too, so no stale marker keeps a number.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.next_id = 0;
    }

    // Build the marker text: lines when over the line limit, otherwise characters.
    pub fn marker_text(id: u64, line_count: usize, char_count: usize) -> String {
        if line_count > MAX_LINES {
            format!("{PREFIX}{id} +{line_count} lines]")
        } else {
            format!("{PREFIX}{id} {char_count} chars]")
        }
    }

    // Restore every marker to its original; one whose original is missing stays verbatim.
    pub fn expand(&self, text: &str) -> String {
        if !text.contains(PREFIX) {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        let markers = find_markers(&chars);
        if markers.is_empty() {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut cursor = 0usize;
        for m in &markers {
            out.extend(&chars[cursor..m.start]);
            match self.get(m.id) {
                Some(content) => {
                    // Fence it on its own lines so inline pastes do not swallow the surrounding sentence.
                    out.push_str("\n```pasted content\n");
                    out.push_str(content);
                    if !content.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str("```\n");
                }
                None => out.extend(&chars[m.start..m.end]),
            }
            cursor = m.end;
        }
        out.extend(&chars[cursor..]);
        out
    }
}

// Whether this text should be folded.
pub fn should_collapse(text: &str) -> bool {
    let lines = text.split('\n').count();
    let chars = text.chars().count();
    lines > MAX_LINES || chars > MAX_CHARS
}

// Scan out every valid marker in the text, ascending by position; hand-written to work in char indexes.
pub fn find_markers(chars: &[char]) -> Vec<Marker> {
    let prefix: Vec<char> = PREFIX.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + prefix.len() <= chars.len() {
        if chars[i..i + prefix.len()] == prefix[..]
            && let Some((id, end)) = parse_marker_at(chars, i)
        {
            out.push(Marker { id, start: i, end });
            i = end;
            continue;
        }
        i += 1;
    }
    out
}

// Try to parse one marker at `start`; returns `(id, end index)`.
fn parse_marker_at(chars: &[char], start: usize) -> Option<(u64, usize)> {
    let mut i = start + PREFIX.chars().count();

    let digits_from = i;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_from {
        return None;
    }
    let id: u64 = chars[digits_from..i]
        .iter()
        .collect::<String>()
        .parse()
        .ok()?;

    // Optional quantity segment: ` +N lines` or ` N chars`.
    if i < chars.len() && chars[i] == ' ' {
        let save = i;
        i += 1;
        if i < chars.len() && chars[i] == '+' {
            i += 1;
        }
        let num_from = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == num_from || i >= chars.len() || chars[i] != ' ' {
            i = save;
        } else {
            i += 1;
            // The unit word must be lines or chars, followed by the closing bracket.
            let rest: String = chars[i..].iter().take(5).collect();
            if rest == "lines" || rest == "chars" {
                i += 5;
            } else {
                i = save;
            }
        }
    }

    if i < chars.len() && chars[i] == ']' {
        Some((id, i + 1))
    } else {
        None
    }
}

// Find the marker straddling `pos`; the two flags decide whether each endpoint counts.
pub fn marker_spanning(
    chars: &[char],
    pos: usize,
    include_start: bool,
    include_end: bool,
) -> Option<Marker> {
    find_markers(chars).into_iter().find(|m| {
        let left_ok = if include_start {
            pos >= m.start
        } else {
            pos > m.start
        };
        let right_ok = if include_end {
            pos <= m.end
        } else {
            pos < m.end
        };
        left_ok && right_ok
    })
}

// Grow `[start, end)` outward until it covers every marker it touches, so deletion removes a marker whole.
pub fn expand_over_markers(chars: &[char], start: usize, end: usize) -> (usize, usize) {
    let markers = find_markers(chars);
    if markers.is_empty() {
        return (start, end);
    }
    let mut lo = start;
    let mut hi = end;
    loop {
        let mut changed = false;
        for m in &markers {
            if lo < m.end && hi > m.start {
                if m.start < lo {
                    lo = m.start;
                    changed = true;
                }
                if m.end > hi {
                    hi = m.end;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    (lo, hi)
}
