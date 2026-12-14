// The wire's block types, summaries and role styling shared by the tree and the hub.

use serde_json::{Value, json};

use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::{Accent, fixed};
use crate::ui::tui::zone::Val;

fn short_kind(kind: &str) -> &str {
    match kind {
        "user" => "user",
        "wake" => "wake",
        "assistant" => "assistant",
        "reasoning" => "reasoning",
        "tool_request" => "tool_call",
        "tool_result" => "tool_result",
        _ => "block",
    }
}

// One block's id, short role kind, and one-line summary (`kind: first line` or `kind: #id`).
pub fn block_summary(row: &Value) -> Option<(i64, String, String)> {
    let id = row.i64("id")?;
    let kind = short_kind(row.opt_str("kind")?);
    let lead = ["content", "text", "name", "args", "result"]
        .iter()
        .filter_map(|key| row.opt_str(key))
        .find(|text| !text.trim().is_empty())
        .unwrap_or("");
    let first = lead.lines().next().unwrap_or("").trim();
    let summary = if first.is_empty() {
        format!("{kind}: #{id}")
    } else {
        format!("{kind}: {first}")
    };
    Some((id, kind.to_string(), summary))
}

// Splits `"user: text"` into `("user", "text")`; without a colon the role is empty.
pub fn split_role(text: &str) -> (&str, &str) {
    text.split_once(": ").unwrap_or(("", text))
}

// The localized label for a block role, empty when there is no role prefix.
pub fn role_label(role: &str, lang: Lang) -> String {
    if role.is_empty() {
        String::new()
    } else {
        super::text(lang, &format!("role_{role}"), json!({}))
    }
}

// Role to color; the five roles are pairwise distinct.
pub fn role_color(kind: &str, accent: &Accent) -> ratatui::style::Color {
    match kind {
        "user" => accent.color(),
        "assistant" => fixed::TREE_ASSISTANT,
        "tool_call" => fixed::TREE_TOOL_CALL,
        "tool_result" => fixed::TREE_TOOL_RESULT,
        "reasoning" => fixed::TREE_REASONING,
        _ => fixed::DIM,
    }
}
