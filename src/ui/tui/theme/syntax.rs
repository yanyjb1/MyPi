// The syntax palette: nine ink words, and the colors a theme file gives them.

use std::path::Path;

use ratatui::style::Color;
use serde_json::Value;

// One row per ink: the word a span carries, the token a theme file spells it with, and the titanium color that paints it when no file answers.
const INKS: [(&str, &str, Color); 9] = [
    ("comment", "syntaxComment", rgb(0x8d, 0x94, 0xa3)),
    ("keyword", "syntaxKeyword", rgb(0x00, 0xb4, 0xff)),
    ("function", "syntaxFunction", rgb(0x00, 0xff, 0x88)),
    ("string", "syntaxString", rgb(0xdc, 0xbe, 0x73)),
    ("number", "syntaxNumber", rgb(0xff, 0xb3, 0x47)),
    ("type", "syntaxType", rgb(0x00, 0xb4, 0xff)),
    ("operator", "syntaxOperator", rgb(0x00, 0xb4, 0xff)),
    ("punctuation", "syntaxPunctuation", rgb(0x9c, 0xa3, 0xb0)),
    ("variable", "syntaxVariable", rgb(0xc4, 0xb5, 0xfd)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

// The nine inks of one theme; titanium until a file says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Syntax {
    inks: [Color; 9],
}

impl Default for Syntax {
    fn default() -> Self {
        let mut inks = [Color::Reset; 9];
        for (at, (_, _, color)) in INKS.iter().enumerate() {
            inks[at] = *color;
        }
        Syntax { inks }
    }
}

impl Syntax {
    // The color one ink word paints; a word outside the nine paints nothing.
    pub fn color(&self, ink: &str) -> Option<Color> {
        let at = INKS.iter().position(|(word, _, _)| *word == ink)?;
        Some(self.inks[at])
    }

    // A palette file, whole or in part: a token the file leaves out, or cannot be read as a color, keeps the default. A file that will not read at all is the default palette.
    pub fn load(path: &Path) -> Syntax {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Syntax::default();
        };
        let Ok(root) = serde_json::from_str::<Value>(&text) else {
            return Syntax::default();
        };
        let Some(colors) = root.get("colors") else {
            return Syntax::default();
        };
        let vars = root.get("vars");
        let mut out = Syntax::default();
        for (at, (word, token, _)) in INKS.iter().enumerate() {
            let raw = colors.get(word).or_else(|| colors.get(token));
            if let Some(color) = raw.and_then(|raw| paint(raw, vars, 0)) {
                out.inks[at] = color;
            }
        }
        out
    }
}

// One color a theme file wrote: `#rrggbb`, a 256-color index, a `vars` name, or empty text for the terminal's own foreground.
fn paint(raw: &Value, vars: Option<&Value>, depth: u8) -> Option<Color> {
    if depth > 8 {
        return None;
    }
    if let Some(index) = raw.as_u64() {
        return u8::try_from(index).ok().map(Color::Indexed);
    }
    let text = raw.as_str()?;
    if text.is_empty() {
        return Some(Color::Reset);
    }
    if let Some(hex) = text.strip_prefix('#') {
        return hex_color(hex);
    }
    vars.and_then(|vars| vars.get(text))
        .and_then(|next| paint(next, vars, depth + 1))
}

pub(super) fn hex_color(hex: &str) -> Option<Color> {
    if hex.len() != 6 {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some(Color::Rgb(byte(0)?, byte(2)?, byte(4)?))
}
