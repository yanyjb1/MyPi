// The JSON parser: serde_json judges a text in process, and its own position is the line a refusal names.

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
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(_) => Outcome::Parsed,
        Err(e) => Outcome::Unparsed(Unparsed {
            line: Some(e.line()),
            column: Some(e.column()),
            message: e.to_string(),
        }),
    }
}
