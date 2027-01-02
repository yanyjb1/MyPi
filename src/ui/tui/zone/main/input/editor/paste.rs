// Fold markers for large pastes: a big paste becomes one atomic marker, expanded to a fenced block on submit.

use std::collections::HashMap;

pub const MAX_LINES: usize = 10;
pub const MAX_CHARS: usize = 1000;
const PREFIX: &str = "[paste #";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marker {
    pub id: u64,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Default)]
pub struct PasteStore {
    entries: HashMap<u64, String>,
    next_id: u64,
}

impl PasteStore {
    pub fn add(&mut self, text: String) -> u64 {
        self.next_id += 1;
        self.entries.insert(self.next_id, text);
        self.next_id
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.next_id = 0;
    }

    pub fn marker_text(id: u64, line_count: usize, char_count: usize) -> String {
        if line_count > MAX_LINES {
            format!("{PREFIX}{id} +{line_count} lines]")
        } else {
            format!("{PREFIX}{id} {char_count} chars]")
        }
    }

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
            match self.entries.get(&m.id) {
                Some(content) => {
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

pub fn should_collapse(text: &str) -> bool {
    text.split('\n').count() > MAX_LINES || text.chars().count() > MAX_CHARS
}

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
    if chars.get(i) == Some(&' ') {
        let save = i;
        i += 1;
        if chars.get(i) == Some(&'+') {
            i += 1;
        }
        let num_from = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == num_from || chars.get(i) != Some(&' ') {
            i = save;
        } else {
            i += 1;
            let rest: String = chars[i..].iter().take(5).collect();
            if rest == "lines" || rest == "chars" {
                i += 5;
            } else {
                i = save;
            }
        }
    }
    (chars.get(i) == Some(&']')).then_some((id, i + 1))
}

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

pub fn expand_over_markers(chars: &[char], start: usize, end: usize) -> (usize, usize) {
    let markers = find_markers(chars);
    let (mut lo, mut hi) = (start, end);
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
