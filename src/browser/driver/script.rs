// Page-side script helpers shared by the pointer code and the drivers.

use serde_json::json;

// A selector as the JavaScript literal the page-side scripts expect.
pub(crate) fn quoted(script: &str, selector: &str) -> String {
    script.replace("%SELECTOR%", &json!(selector).to_string())
}

// One key per grapheme cluster, so a composed character is not split into a base and a mark.
pub(crate) fn clusters(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut mark = false;
    for character in value.chars() {
        let joining = matches!(character, '\u{200d}' | '\u{fe0f}')
            || (0x300..=0x36f).contains(&(character as u32));
        match (mark, out.last_mut()) {
            (true, Some(last)) => last.push(character),
            _ => out.push(character.to_string()),
        }
        mark = joining;
    }
    out
}
