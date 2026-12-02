// Tool calls stitched out of stream deltas: the one place that decides a call ever became whole.

use anyhow::Result;
use serde_json::Value;

use super::super::message::WireCall;
use super::super::retry::Failure;
use super::broken_calls;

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

    // Take the calls out whole. A call the wire never closed is a retryable failure; an interrupted reply drops its calls without error.
    pub fn finish(self, interrupted: bool, ending: Option<&str>) -> Result<Vec<WireCall>> {
        let mut calls = self.pending;
        calls.sort_by_key(|(index, _)| *index);
        let mut whole: Vec<WireCall> = calls.into_iter().map(|(_, call)| call).collect();
        if interrupted {
            return Ok(Vec::new());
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
