// Truncation by display width.

use super::width::{char_width, display_width};

// Keep the longest prefix that fits; return it with its width.
pub fn take_width(s: &str, max: usize) -> (String, usize) {
    let mut out = String::new();
    let mut width = 0usize;
    for ch in s.chars() {
        let cell = char_width(ch);
        if width + cell > max {
            break;
        }
        out.push(ch);
        width += cell;
    }
    (out, width)
}

// Clip to `max` display columns, reserving one column for `…` when truncated.
pub fn clip(s: &str, max: usize) -> String {
    if display_width(s) <= max {
        return s.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let (mut cut, _) = take_width(s, max.saturating_sub(1));
    cut.push('…');
    cut
}
