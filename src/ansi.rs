// ANSI escape-sequence handling: a leaf utility with no dependencies, stripping CSI, OSC, and two-byte forms.

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.peek().copied() {
            // CSI: ESC [ params intermediates final-byte(@..~)
            Some('[') => {
                chars.next();
                for n in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&n) {
                        break;
                    }
                }
            }
            // OSC: ESC ] ... (BEL | ESC \)
            Some(']') => {
                chars.next();
                while let Some(n) = chars.next() {
                    if n == '\u{7}' {
                        break;
                    }
                    if n == '\u{1b}' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            // Escape with intermediates: ESC + (0x20..=0x2f)* + one final byte
            // (e.g. `ESC ( B`, the charset designation).
            Some(n) if ('\u{20}'..='\u{2f}').contains(&n) => {
                for m in chars.by_ref() {
                    if !('\u{20}'..='\u{2f}').contains(&m) {
                        break; // the final byte
                    }
                }
            }
            // Two-byte escape (ESC followed by a single final byte).
            Some(_) => {
                chars.next();
            }
            None => {}
        }
    }
    out
}
