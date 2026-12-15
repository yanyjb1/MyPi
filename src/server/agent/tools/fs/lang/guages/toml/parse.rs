// The TOML parser: the toml crate judges a whole document in process, and the byte it refused turns into the line it stands on.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

static MEMO: ParseMemo = ParseMemo::new();

// Whether one text parses. Verdicts are cached by content hash.
pub(crate) fn format(text: &str, _path: &Path, _stop: &Arc<Stop>) -> Outcome {
    MEMO.get_or(hash_text(text), || judge(text))
}

fn judge(text: &str) -> Outcome {
    match toml::from_str::<toml::Table>(text) {
        Ok(_) => Outcome::Parsed,
        Err(e) => {
            let start = e.span().map_or(0, |span| span.start).min(text.len());
            let head = &text[..start];
            let tail = head.rsplit('\n').next().unwrap_or("");
            Outcome::Unparsed(Unparsed {
                line: Some(head.matches('\n').count() + 1),
                column: Some(tail.chars().count() + 1),
                message: e.message().to_string(),
            })
        }
    }
}
