// The JSON parser: serde_json judges strict `.json` in process, while `.jsonc` and `.json5` use the built-in validator.

use std::path::Path;
use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::verdict::{Outcome, ParseMemo, Unparsed, hash_text};

use super::json5;

static MEMO_JSON: ParseMemo = ParseMemo::new();
static MEMO_JSONC: ParseMemo = ParseMemo::new();
static MEMO_JSON5: ParseMemo = ParseMemo::new();

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Json,
    Jsonc,
    Json5,
}

// Classify one path into strict JSON, JSONC, or JSON5 by suffix.
pub(crate) fn kind(path: &Path) -> Kind {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("jsonc") => Kind::Jsonc,
        Some(ext) if ext.eq_ignore_ascii_case("json5") => Kind::Json5,
        _ => Kind::Json,
    }
}

// Whether one text parses. Verdicts are cached by content hash per dialect.
pub(crate) fn format(text: &str, path: &Path, _stop: &Arc<Stop>) -> Outcome {
    match kind(path) {
        Kind::Json => MEMO_JSON.get_or(hash_text(text), || judge_json(text)),
        Kind::Jsonc => MEMO_JSONC.get_or(hash_text(text), || json5::judge(text, false)),
        Kind::Json5 => MEMO_JSON5.get_or(hash_text(text), || json5::judge(text, true)),
    }
}

fn judge_json(text: &str) -> Outcome {
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(_) => Outcome::Parsed,
        Err(e) => Outcome::Unparsed(Unparsed {
            line: Some(e.line()),
            column: Some(e.column()),
            message: e.to_string(),
        }),
    }
}
