// The XML parser: quick-xml judges a text in process, and the byte it refused turns into the line it stands on.

use std::path::Path;
use std::sync::Arc;

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Whether one text parses. Verdicts are cached by content hash.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

fn judge(text: &str) -> Outcome {
    let mut reader = Reader::from_str(text);
    let mut open: Vec<String> = Vec::new();
    loop {
        let at = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Eof) => {
                let Some(last) = open.last() else {
                    return Outcome::Parsed;
                };
                return Outcome::Unparsed(Unparsed {
                    line: None,
                    column: None,
                    message: format!("unclosed element `<{last}>` at the document's end"),
                });
            }
            Ok(Event::Start(tag)) => {
                open.push(tag.name().as_ref().to_string());
            }
            Ok(Event::End(_)) => {
                open.pop();
            }
            Ok(_) => {}
            Err(e) => {
                let head = &text[..at.min(text.len())];
                let tail = head.rsplit('\n').next().unwrap_or("");
                return Outcome::Unparsed(Unparsed {
                    line: Some(head.matches('\n').count() + 1),
                    column: Some(tail.chars().count() + 1),
                    message: e.to_string(),
                });
            }
        }
    }
}
