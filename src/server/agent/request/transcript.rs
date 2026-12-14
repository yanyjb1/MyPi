// Stored messages to wire messages: one translation, no injection.

use std::collections::{BTreeMap, BTreeSet};

use super::message::{ImagePart, Message, WireCall, WireMessage, complete_args};

// State that carries across one rebuild.
#[derive(Default)]
struct Rebuild {
    // How often one call id appeared so far; duplicates are renamed, never merged.
    seen: BTreeMap<String, u32>,
    // A thinking chain waiting for the assistant message it belongs to.
    pending_reasoning: Option<String>,
}

fn bump(counts: &mut BTreeMap<String, u32>, key: &str) -> u32 {
    let slot = counts.entry(key.to_string()).or_insert(0);
    let current = *slot;
    *slot += 1;
    current
}

// A user message's text: the injected parts froze when it was written.
fn user_text(prefix: Option<&str>, content: &str, suffix: Option<&str>) -> String {
    let mut out = String::with_capacity(
        prefix.map_or(0, str::len) + content.len() + suffix.map_or(0, str::len),
    );
    if let Some(prefix) = prefix {
        out.push_str(prefix);
    }
    out.push_str(content);
    if let Some(suffix) = suffix {
        out.push_str(suffix);
    }
    out
}

// Map one stored sequence onto the wire.
pub fn to_wire(messages: &[Message]) -> Vec<WireMessage> {
    let mut state = Rebuild::default();
    let mut out: Vec<WireMessage> = Vec::new();
    let mut pending_text: Option<String> = None;
    // Only calls with a result may go out: a half-open `tool_calls` gets the request rejected.
    let answered: BTreeSet<&str> = messages
        .iter()
        .filter_map(|message| match message {
            Message::Result { call_id, .. } => Some(call_id.as_str()),
            _ => None,
        })
        .collect();

    let mut i = 0;
    while i < messages.len() {
        match &messages[i] {
            Message::User {
                prefix,
                content,
                suffix,
            } => {
                out.push(WireMessage::User {
                    content: user_text(prefix.as_deref(), content, suffix.as_deref()),
                });
                i += 1;
            }
            Message::Assistant { content } => {
                if matches!(
                    messages.get(i + 1),
                    Some(Message::Call { .. } | Message::Result { .. })
                ) {
                    pending_text = Some(content.clone());
                    i += 1;
                    continue;
                }
                out.push(WireMessage::Assistant {
                    content: Some(content.clone()),
                    tool_calls: Vec::new(),
                    reasoning: state.pending_reasoning.take(),
                });
                i += 1;
            }
            Message::Reasoning { content } => {
                state.pending_reasoning = Some(content.clone());
                i += 1;
            }
            Message::Call { .. } | Message::Result { .. } => {
                let end = messages[i..]
                    .iter()
                    .position(|m| !matches!(m, Message::Call { .. } | Message::Result { .. }))
                    .map_or(messages.len(), |offset| i + offset);
                one_batch(
                    &messages[i..end],
                    &mut out,
                    &mut state,
                    pending_text.take(),
                    &answered,
                );
                i = end;
            }
        }
    }
    out
}

// One run of calls and results: an assistant message per batch, then its results.
fn one_batch(
    batch: &[Message],
    out: &mut Vec<WireMessage>,
    state: &mut Rebuild,
    mut opening_text: Option<String>,
    answered: &BTreeSet<&str>,
) {
    // Pair the nth request with the nth result; rename duplicates; drop pairs the wire cannot take.
    let mut wire_ids: BTreeMap<(String, u32), (String, Option<String>)> = BTreeMap::new();
    let mut in_batch: BTreeMap<String, u32> = BTreeMap::new();
    for message in batch {
        if let Message::Call {
            call_id,
            name,
            args,
            ..
        } = message
        {
            let seen = bump(&mut state.seen, call_id);
            let local = bump(&mut in_batch, call_id);
            let arguments = if call_id.trim().is_empty() || name.trim().is_empty() {
                None
            } else {
                replayed_args(args)
            };
            let wire = if seen == 0 {
                call_id.clone()
            } else {
                format!("{call_id}_dup{seen}")
            };
            wire_ids.insert((call_id.clone(), local), (wire, arguments));
        }
    }

    type Group = (
        Option<String>,
        Vec<WireCall>,
        Vec<(String, String, Vec<ImagePart>)>,
    );
    let mut groups: Vec<Group> = Vec::new();
    let mut request_nth: BTreeMap<String, u32> = BTreeMap::new();
    let mut result_nth: BTreeMap<String, u32> = BTreeMap::new();

    for message in batch {
        match message {
            Message::Call {
                call_id,
                name,
                first,
                ..
            } => {
                let nth = bump(&mut request_nth, call_id);
                if *first || groups.is_empty() {
                    groups.push((opening_text.take(), Vec::new(), Vec::new()));
                }
                let Some((wire_id, Some(arguments))) = wire_ids.get(&(call_id.clone(), nth)) else {
                    continue;
                };
                if !answered.contains(call_id.as_str()) {
                    continue;
                }
                groups
                    .last_mut()
                    .expect("just pushed")
                    .1
                    .push(WireCall::new(wire_id, name, arguments));
            }
            Message::Result {
                call_id,
                result,
                images,
            } => {
                let nth = bump(&mut result_nth, call_id);
                // A call the wire cannot carry takes its result with it: a lone tool reply is worse.
                let Some((wire_id, Some(_))) = wire_ids.get(&(call_id.clone(), nth)) else {
                    continue;
                };
                if let Some(group) = groups.last_mut() {
                    group
                        .2
                        .push((wire_id.clone(), result.clone(), images.clone()));
                }
            }
            _ => unreachable!("a batch holds only calls and results"),
        }
    }

    for (opening, calls, results) in groups {
        if calls.is_empty() {
            continue;
        }
        out.push(WireMessage::Assistant {
            content: opening.filter(|t| !t.is_empty()),
            tool_calls: calls,
            // The thinking chain preceded the whole run; only its first batch gets it.
            reasoning: state.pending_reasoning.take(),
        });
        for (call_id, result, images) in results {
            out.push(WireMessage::Tool {
                tool_call_id: call_id,
                content: result,
                images,
            });
        }
    }
}

// One call's arguments as the wire takes them: an empty set becomes `{}`, anything else goes out byte for byte, and a row that was never a whole call stays out.
fn replayed_args(args: &str) -> Option<String> {
    if !complete_args(args) {
        return None;
    }
    Some(if args.trim().is_empty() {
        "{}".to_string()
    } else {
        args.to_string()
    })
}
