// Stored messages to wire messages: one translation, no injection.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::server::agent::contract::message::{
    ImagePart, Message, OutboundCall, WireMessage, complete_args,
};

// State that carries across one rebuild.
#[derive(Default)]
struct Rebuild<'a> {
    // How often one call id appeared so far; duplicates are renamed, never merged.
    seen: BTreeMap<&'a str, u32>,
    // A thinking chain waiting for the assistant message it belongs to.
    pending_reasoning: Option<&'a str>,
}

fn bump<'a>(counts: &mut BTreeMap<&'a str, u32>, key: &'a str) -> u32 {
    let slot = counts.entry(key).or_insert(0);
    let current = *slot;
    *slot += 1;
    current
}

// A user message's text: borrows directly when no injected prefix or suffix is attached.
fn user_text<'a>(
    prefix: Option<&'a str>,
    content: &'a str,
    suffix: Option<&'a str>,
) -> Cow<'a, str> {
    if prefix.is_none() && suffix.is_none() {
        return Cow::Borrowed(content);
    }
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
    Cow::Owned(out)
}

// Map one stored sequence onto the wire without copying message payloads.
pub fn to_wire<'a>(messages: &'a [Message]) -> Vec<WireMessage<'a>> {
    let mut state = Rebuild::default();
    let mut out: Vec<WireMessage<'a>> = Vec::with_capacity(messages.len());
    let mut pending_text: Option<&'a str> = None;
    // Only calls with a result may go out: a half-open `tool_calls` gets the request rejected.
    let answered: BTreeSet<&'a str> = messages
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
                    pending_text = Some(content.as_str());
                    i += 1;
                    continue;
                }
                out.push(WireMessage::Assistant {
                    content: Some(content.as_str()),
                    tool_calls: Vec::new(),
                    reasoning: state.pending_reasoning.take(),
                });
                i += 1;
            }
            Message::Reasoning { content } => {
                state.pending_reasoning = Some(content.as_str());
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
fn one_batch<'a>(
    batch: &'a [Message],
    out: &mut Vec<WireMessage<'a>>,
    state: &mut Rebuild<'a>,
    mut opening_text: Option<&'a str>,
    answered: &BTreeSet<&'a str>,
) {
    // Pair the nth request with the nth result; rename duplicates; drop pairs the wire cannot take.
    let mut wire_ids: BTreeMap<(&'a str, u32), (Cow<'a, str>, Option<&'a str>)> = BTreeMap::new();
    let mut in_batch: BTreeMap<&'a str, u32> = BTreeMap::new();
    for message in batch {
        if let Message::Call {
            call_id,
            name,
            args,
            ..
        } = message
        {
            let id = call_id.as_str();
            let seen = bump(&mut state.seen, id);
            let local = bump(&mut in_batch, id);
            let arguments = if id.trim().is_empty() || name.trim().is_empty() {
                None
            } else {
                replayed_args(args)
            };
            let wire = if seen == 0 {
                Cow::Borrowed(id)
            } else {
                Cow::Owned(format!("{id}_dup{seen}"))
            };
            wire_ids.insert((id, local), (wire, arguments));
        }
    }

    type Group<'g> = (
        Option<&'g str>,
        Vec<OutboundCall<'g>>,
        Vec<(Cow<'g, str>, &'g str, &'g [ImagePart])>,
    );
    let mut groups: Vec<Group<'a>> = Vec::new();
    let mut request_nth: BTreeMap<&'a str, u32> = BTreeMap::new();
    let mut result_nth: BTreeMap<&'a str, u32> = BTreeMap::new();

    for message in batch {
        match message {
            Message::Call {
                call_id,
                name,
                first,
                ..
            } => {
                let id = call_id.as_str();
                let nth = bump(&mut request_nth, id);
                if *first || groups.is_empty() {
                    groups.push((opening_text.take(), Vec::new(), Vec::new()));
                }
                let Some((wire_id, Some(arguments))) = wire_ids.get(&(id, nth)) else {
                    continue;
                };
                if !answered.contains(id) {
                    continue;
                }
                groups
                    .last_mut()
                    .expect("just pushed")
                    .1
                    .push(OutboundCall {
                        id: wire_id.clone(),
                        name: name.as_str(),
                        arguments,
                    });
            }
            Message::Result {
                call_id,
                result,
                images,
            } => {
                let id = call_id.as_str();
                let nth = bump(&mut result_nth, id);
                // A call the wire cannot carry takes its result with it: a lone tool reply is worse.
                let Some((wire_id, Some(_))) = wire_ids.get(&(id, nth)) else {
                    continue;
                };
                if let Some(group) = groups.last_mut() {
                    group
                        .2
                        .push((wire_id.clone(), result.as_str(), images.as_slice()));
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
fn replayed_args(args: &str) -> Option<&str> {
    if !complete_args(args) {
        return None;
    }
    Some(if args.trim().is_empty() { "{}" } else { args })
}
