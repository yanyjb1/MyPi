// Parse one raw judge call into a typed built-in invocation.

use std::collections::BTreeMap;

use serde_json::Value;

use super::super::runtime::judge::{JudgeError, RawJudgeCall};
use super::super::spec;

// A dynamic probe request from the judge: whom to ask, what to ask, and how many attempts each.
pub(crate) struct ProbeRequest {
    pub who: Vec<String>,
    pub ask: Vec<String>,
    pub times: usize,
}

pub(crate) enum ParsedCall {
    Say { to: String, text: String },
    Wake(BTreeMap<String, String>),
    Log { data: Value },
    NextRound,
    Probe(ProbeRequest),
    Stop,
    Retry { role: String },
}

pub(crate) fn parse_call(
    raw: &RawJudgeCall,
    roles: &BTreeMap<String, spec::RoleSpec>,
) -> std::result::Result<ParsedCall, JudgeError> {
    let invalid = |detail: String| JudgeError::InvalidCall {
        call: raw.call.clone(),
        detail,
    };

    match raw.call.as_str() {
        "say" => {
            let obj = raw
                .args
                .as_object()
                .ok_or_else(|| invalid("`args` must be an object with `to` and `text`".into()))?;
            let to = obj
                .get("to")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("missing string field `args.to`".into()))?;
            if to != "all" && !roles.contains_key(to) {
                return Err(invalid(format!("unknown target role `{to}`")));
            }
            let text = obj
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("missing string field `args.text`".into()))?;
            Ok(ParsedCall::Say {
                to: to.to_string(),
                text: text.to_string(),
            })
        }
        "wake" => {
            let obj = raw
                .args
                .as_object()
                .ok_or_else(|| invalid("`args` must be an object mapping role -> prompt".into()))?;
            let mut map = BTreeMap::new();
            for (role, val) in obj {
                if !roles.contains_key(role) {
                    return Err(invalid(format!("unknown role `{role}`")));
                }
                let prompt = val
                    .as_str()
                    .ok_or_else(|| invalid(format!("prompt for role `{role}` must be a string")))?;
                map.insert(role.clone(), prompt.to_string());
            }
            Ok(ParsedCall::Wake(map))
        }
        "log" => {
            let obj = raw
                .args
                .as_object()
                .ok_or_else(|| invalid("`args` must be an object with `data`".into()))?;
            let data = obj
                .get("data")
                .cloned()
                .ok_or_else(|| invalid("missing field `args.data`".into()))?;
            Ok(ParsedCall::Log { data })
        }
        "next_round" => {
            if !raw.args.is_null() && !raw.args.is_object() {
                return Err(invalid("`args` must be omitted or an object".into()));
            }
            Ok(ParsedCall::NextRound)
        }
        "probe" => {
            let obj = raw.args.as_object().ok_or_else(|| {
                invalid("`args` must be an object with `who`, `ask` and `times`".into())
            })?;
            let who_items = obj
                .get("who")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("missing array field `args.who`".into()))?;
            let mut who = Vec::with_capacity(who_items.len());
            for item in who_items {
                let name = item
                    .as_str()
                    .ok_or_else(|| invalid("`args.who` entries must be strings".into()))?;
                if !roles.contains_key(name) {
                    return Err(invalid(format!("unknown role `{name}`")));
                }
                who.push(name.to_string());
            }
            if who.is_empty() {
                return Err(invalid("`args.who` cannot be empty".into()));
            }
            let ask_items = obj
                .get("ask")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("missing array field `args.ask`".into()))?;
            let mut ask = Vec::with_capacity(ask_items.len());
            for item in ask_items {
                let question = item
                    .as_str()
                    .ok_or_else(|| invalid("`args.ask` entries must be strings".into()))?;
                ask.push(question.to_string());
            }
            if ask.is_empty() {
                return Err(invalid("`args.ask` cannot be empty".into()));
            }
            let times = match obj.get("times") {
                None | Some(Value::Null) => 1,
                Some(value) => value
                    .as_u64()
                    .filter(|&n| n >= 1)
                    .ok_or_else(|| invalid("`args.times` must be a positive integer".into()))?
                    as usize,
            };
            Ok(ParsedCall::Probe(ProbeRequest { who, ask, times }))
        }
        "retry" => {
            let obj = raw
                .args
                .as_object()
                .ok_or_else(|| invalid("`args` must be an object with `role`".into()))?;
            let role = obj
                .get("role")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("missing string field `args.role`".into()))?;
            match roles.get(role) {
                Some(spec) if !spec.human => {}
                Some(_) => return Err(invalid(format!("role `{role}` is human, cannot retry"))),
                None => return Err(invalid(format!("unknown role `{role}`"))),
            }
            Ok(ParsedCall::Retry {
                role: role.to_string(),
            })
        }
        "stop" => {
            if !raw.args.is_null() && !raw.args.is_object() {
                return Err(invalid("`args` must be omitted or an object".into()));
            }
            Ok(ParsedCall::Stop)
        }
        _ => Err(invalid(
            "unknown built-in function (expected say, wake, log, next_round, probe, retry, or stop)"
                .into(),
        )),
    }
}

// Fold the inbox backlog and this wake prompt into each role's one user message.
pub(crate) fn build_wake_turns(
    inboxes: &mut BTreeMap<String, Vec<String>>,
    wake: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut turns = BTreeMap::new();
    for (role, prompt) in wake {
        let mut parts = inboxes
            .get_mut(&role)
            .map(std::mem::take)
            .unwrap_or_default();
        if !prompt.is_empty() {
            parts.push(prompt);
        }
        turns.insert(role, parts.join("\n"));
    }
    turns
}
