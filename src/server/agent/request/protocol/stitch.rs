// Tool calls stitched out of stream deltas: the one place that decides a call ever became whole.

use anyhow::Result;
use serde_json::Value;

use super::super::retry::Failure;
use super::broken_calls;
use crate::server::agent::contract::message::WireCall;

// Calls accumulating across deltas, keyed by the index the wire uses.
#[derive(Default)]
pub struct Calls {
    pending: Vec<(u64, WireCall)>,
}

impl Calls {
    // Absorb one delta. Every argument fragment is handed to `emit` with its call id and name; a delta naming no slot fails, since placing it would merge two calls into one.
    pub fn feed(&mut self, delta: &Value, emit: &mut dyn FnMut(&str, &str, &str)) -> Result<()> {
        let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) else {
            return Ok(());
        };
        for raw in calls {
            let Some(index) = raw.get("index").and_then(Value::as_u64) else {
                anyhow::bail!("a tool call delta arrived without `index`");
            };
            let entry = match self.pending.iter_mut().find(|(i, _)| *i == index) {
                Some((_, call)) => call,
                None => {
                    self.pending.push((
                        index,
                        WireCall::new(String::new(), String::new(), String::new()),
                    ));
                    &mut self.pending.last_mut().expect("just pushed").1
                }
            };
            if let Some(id) = raw.get("id").and_then(Value::as_str)
                && !id.is_empty()
            {
                entry.id = id.to_string();
            }
            let Some(function) = raw.get("function") else {
                continue;
            };
            if let Some(name) = function.get("name").and_then(Value::as_str)
                && !name.is_empty()
            {
                entry.function.name = name.to_string();
            }
            if let Some(piece) = function.get("arguments").and_then(Value::as_str) {
                if piece.is_empty() {
                    continue;
                }
                entry.function.arguments.push_str(piece);
                let (id, name) = (entry.id.clone(), entry.function.name.clone());
                emit(&id, &name, piece);
            }
        }
        Ok(())
    }

    // Take the calls out whole. A call the wire never closed is a retryable failure; a reply the user stopped keeps every call it had begun, its arguments cut back to what the stream left whole.
    pub fn finish(self, interrupted: bool, ending: Option<&str>) -> Result<Vec<WireCall>> {
        let mut calls = self.pending;
        calls.sort_by_key(|(index, _)| *index);
        let mut whole: Vec<WireCall> = calls.into_iter().map(|(_, call)| call).collect();
        if interrupted {
            for call in &mut whole {
                call.function.arguments = salvage(&call.function.arguments);
            }
            return Ok(whole);
        }
        let declared = whole.len();
        whole.retain(WireCall::complete);
        let dropped = declared - whole.len();
        if dropped > 0 {
            return Err(Failure::BrokenCall {
                detail: broken_calls(dropped, ending),
            }
            .into());
        }
        Ok(whole)
    }
}

// A call's arguments as the user's stop left them: cut back to the last whole value, with the brackets still open closed, so the call reaches the tool layer as one object. A value still streaming when the stop landed is dropped.
fn salvage(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut stack: Vec<char> = Vec::new();
    // Where the last few values ended, with the brackets open there; the newest that still parses wins, since the last value may be a key whose value never arrived.
    let mut ends: Vec<(usize, Vec<char>)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        // Only a value's end is a place to cut: an opening bracket alone is not one, and a key with no value parses as nothing.
        let (after, value) = match chars[i] {
            open @ ('{' | '[') => {
                stack.push(open);
                (i + 1, false)
            }
            '}' | ']' => {
                stack.pop();
                (i + 1, true)
            }
            '"' => match closing(&chars, i + 1) {
                Some(after) => (after, true),
                None => break,
            },
            ',' | ':' | ' ' | '\t' | '\r' | '\n' => (i + 1, false),
            _ => {
                let mut j = i;
                while j < chars.len()
                    && !matches!(chars[j], ',' | '}' | ']' | ' ' | '\t' | '\r' | '\n')
                {
                    j += 1;
                }
                // A token that runs off the end was still streaming.
                if j == chars.len() {
                    break;
                }
                (j, true)
            }
        };
        i = after;
        if value {
            ends.push((i, stack.clone()));
            if ends.len() > 8 {
                ends.remove(0);
            }
        }
    }
    for (end, open) in ends.iter().rev() {
        let mut out: String = chars[..*end].iter().collect();
        for bracket in open.iter().rev() {
            out.push(if *bracket == '{' { '}' } else { ']' });
        }
        if serde_json::from_str::<Value>(&out).is_ok_and(|value| value.is_object()) {
            return out;
        }
    }
    "{}".to_string()
}

// The index just past the string opening at `from`, or `None` when the stream never closed it.
fn closing(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}
