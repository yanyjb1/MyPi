// The YAML parser: serde_yaml judges every document of a text in process, one after another.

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
    use serde::Deserialize as _;
    for document in serde_yaml::Deserializer::from_str(text) {
        if let Err(e) = serde_yaml::Value::deserialize(document) {
            let at = e.location();
            return Outcome::Unparsed(Unparsed {
                line: at.as_ref().map(serde_yaml::Location::line),
                column: at.as_ref().map(serde_yaml::Location::column),
                message: e.to_string(),
            });
        }
    }
    Outcome::Parsed
}
