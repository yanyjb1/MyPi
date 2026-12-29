// End-of-run bill: sum every branch role's session-tree usage and print one amount for the run,
// plus shared config queries (`ui.lang`, `ui.tui.fx.currency`) over the existing IPC session.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;
use crate::ui::session::Session;

use super::super::checkpoint::Checkpoint;
use super::super::spec::Experiment;

const CURRENCY_KEY: &str = "config.ui.tui.fx.currency";
const LANG_KEY: &str = "config.ui.lang";

// Read the user's configured UI language (`zh` or `en`), defaulting to `en` when unreadable.
pub(crate) fn read_ui_lang(endpoint: &Endpoint) -> String {
    let Ok(session) = Session::open(endpoint.clone(), None) else {
        return "en".to_string();
    };
    let lang = read_config_str(&session, LANG_KEY)
        .filter(|v| v == "zh" || v == "en")
        .unwrap_or_else(|| "en".to_string());
    session.close();
    session.hang_up();
    lang
}

// Read the whole experiment's bill (each role session tree sums its own forks) and print it once.
pub(crate) fn print_bill(
    endpoint: &Endpoint,
    out_dir: &Path,
    exp: &Experiment,
    lang: &str,
) -> Result<()> {
    let mut roots = BTreeSet::new();
    for branch in &exp.branches {
        if let Some(cp) = Checkpoint::load(&out_dir.join(&branch.branch_id))? {
            for &sid in cp.sessions.values() {
                roots.insert(sid);
            }
        }
    }
    if roots.is_empty() {
        return Ok(());
    }

    let Ok(session) = Session::open(endpoint.clone(), None) else {
        return Ok(());
    };
    let res = print_bill_with_session(&session, &roots, lang);
    session.close();
    session.hang_up();
    res
}

fn print_bill_with_session(session: &Session, roots: &BTreeSet<i64>, lang: &str) -> Result<()> {
    let currency = read_currency(session);
    let mut cny = 0.0;
    let mut usd = 0.0;
    let mut prompt = 0i64;
    let mut completion = 0i64;
    for &sid in roots {
        if let Some(usage) = ask(session, "usage", json!({ "session": sid }))? {
            cny += usage["cny"].as_f64().unwrap_or(0.0);
            usd += usage["usd"].as_f64().unwrap_or(0.0);
            prompt += usage["prompt_tokens"].as_i64().unwrap_or(0);
            completion += usage["completion_tokens"].as_i64().unwrap_or(0);
        }
    }

    let (symbol, amount) = if currency == "USD" {
        ("$", usd)
    } else {
        ("¥", cny)
    };
    if lang == "zh" {
        eprintln!(
            "[orchestra] 本次推演金额：{symbol}{amount:.4}（输入 {prompt} / 输出 {completion} tokens）"
        );
    } else {
        eprintln!(
            "[orchestra] run cost: {symbol}{amount:.4} (prompt {prompt} / completion {completion} tokens)"
        );
    }
    Ok(())
}

// The configured display currency, defaulting to CNY when unreadable.
fn read_currency(session: &Session) -> String {
    read_config_str(session, CURRENCY_KEY)
        .filter(|name| name == "USD" || name == "CNY")
        .unwrap_or_else(|| "CNY".to_string())
}

fn read_config_str(session: &Session, key: &str) -> Option<String> {
    ask(session, "config", json!({ "key": key }))
        .ok()
        .flatten()
        .and_then(|value| value["value"].as_str().map(str::to_string))
}

// One call round trip: the matching reply payload, or `None` on a dead or erroring connection.
fn ask(session: &Session, name: &str, payload: Value) -> Result<Option<Value>> {
    if !session.send(Frame::new("call", name, payload)) {
        return Ok(None);
    }
    while let Some(frame) = session.next() {
        if frame.kind == "local" && frame.name == "opened" {
            continue;
        }
        if frame.kind == "error" || frame.payload.get("error").is_some() {
            return Ok(None);
        }
        if frame.kind == "call" && frame.name == name {
            return Ok(Some(frame.payload));
        }
    }
    Ok(None)
}
