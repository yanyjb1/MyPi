// The front door: one batch in, one result per call out. Gates, decode, run, stamp, measure.

use std::sync::mpsc::Sender;
use std::time::Instant;

use anyhow::Result;

use super::contract::call::{Batch, INTERRUPTED};
use super::contract::env::{Env, Limits};
use super::contract::output::{ToolOutput, ToolResult};
use super::contract::view::Child;
use super::fs::{audit, grep, read};
use super::registry;
use super::spec::{Args, ToolProgress};
use super::subagent::FINAL;
use crate::platform::time::now_stamp;
use crate::server::agent::contract::live::{Element, Event, ToolEvent, Truncation};
use crate::server::agent::contract::types::{ItemOk, Spill, ToolCall};

// The one implementation of [`Batch`]. Everything a run needs arrives in its [`Env`].
pub struct Engine;

impl Batch for Engine {
    fn run(
        &self,
        env: &mut Env,
        calls: &[ToolCall],
        out: Sender<Event>,
    ) -> Result<Vec<ToolResult>> {
        env.run.clear();
        env.run.batch = calls.to_vec();
        // One plan for the whole batch: every file a write or splice names is snapshotted once, before anything lands.
        env.run.plan = super::fs::transaction::prepare(env);
        let child = env.defaults.source.child(env.session);
        let mut halted = false;
        let mut results = Vec::with_capacity(calls.len());
        for call in calls {
            // A tool's own stop (`final submit`) leaves the calls after it unstarted and unnamed.
            if halted {
                break;
            }
            // The user's stop is the other way round: a call that had already been asked for has a result whether or not it ever ran.
            if env.stop.is_stopped() {
                results.push(interrupted(call));
                continue;
            }
            let result = self.one(
                env,
                call,
                &out,
                child.as_deref(),
                Instant::now(),
                &mut halted,
            );
            results.push(result);
        }

        // The batch's one check: every written answer is finished here, and the crate's report rides on the last written answer.
        audit::settle(env, &mut results);
        // The batch is over: drop every per-batch artifact and hand loader pages back, so nothing outlives the batch.
        env.run.clear();
        Ok(results)
    }
}

impl Engine {
    fn one(
        &self,
        env: &mut Env,
        call: &ToolCall,
        out: &Sender<Event>,
        child: Option<&dyn Child>,
        started: Instant,
        halted: &mut bool,
    ) -> ToolResult {
        env.run.current = call.call_id.clone();
        let Some(tool) = registry::spec(&call.name) else {
            let why = format!("unknown tool: {}", call.name);
            return self.refused(env, call, out, &why, started);
        };
        if !env.allows(tool.name) {
            let why = format!("tool `{}` is disabled by the active profile", tool.name);
            return self.refused(env, call, out, &why, started);
        }
        let charged = tool.name != FINAL.name;
        if charged && child.is_some_and(|c| c.left() == 0) {
            let why = "tool-call budget exhausted; finish with `final submit`";
            return self.refused(env, call, out, why, started);
        }
        let stated = call
            .intent
            .as_deref()
            .is_some_and(|intent| !intent.trim().is_empty());
        if !stated {
            return self.refused(
                env,
                call,
                out,
                "missing argument `intent`: 2-6 capitalized words, present participle",
                started,
            );
        }
        let args = match Args::fill(tool.params, &call.args) {
            Ok(args) => args,
            Err(e) => {
                let why = e.to_string();
                return self.refused(env, call, out, &why, started);
            }
        };
        self.start(env, call, out);
        // A stop that lands while this call runs is the front door's to report, not the tool's.
        let arrived_before_stop = !env.stop.is_stopped();

        let tx = out.clone();
        let id = call.call_id.clone();
        let session = env.session;
        let mut progress = |event: ToolProgress| {
            let ToolProgress::Output(text) = event;
            let _ = tx.send(Event {
                session,
                element: Element::Tool(ToolEvent::Progress {
                    call_id: id.clone(),
                    text,
                }),
            });
        };
        let mut produced = match (tool.run)(env, &args, &mut progress) {
            Ok(out) => out,
            Err(e) => {
                // A tool that returns an error failed, whatever ended it: the stop's word rides along when the stop is why.
                let reason =
                    (arrived_before_stop && env.stop.is_stopped()).then(|| INTERRUPTED.to_string());
                let text = format!("{e:#}");
                let why = match &reason {
                    Some(reason) => format!("{text}\n[{reason}]"),
                    None => text.clone(),
                };
                let items = vec![ItemOk::failed(why)];
                self.end(env, call, out, &items, &text, None, started, None);
                return failed(call, items, text, started, reason);
            }
        };
        if charged && let Some(child) = child {
            child.charge();
        }

        let ts = now_stamp();
        for effect in &mut produced.effects {
            effect.stamp(&ts);
        }
        let ToolOutput {
            text,
            items,
            images,
            memo,
            effects,
            stop,
            fail,
        } = produced;
        let reason = fail.or_else(|| {
            (arrived_before_stop && env.stop.is_stopped()).then(|| INTERRUPTED.to_string())
        });
        // `read` and `grep` bound their own text, so the front door never spills them.
        let own = tool.name == read::TOOL.name || tool.name == grep::TOOL.name;
        let (text, spill, truncated) = if own {
            (text, None, None)
        } else {
            measure(tool.name, env.defaults.limits, text)
        };
        let items = outcomes(items, reason.as_deref(), &text);
        let memo = memo.map(|value| serde_json::to_string(&value).unwrap_or_default());
        self.end(
            env,
            call,
            out,
            &items,
            &text,
            memo.as_deref(),
            started,
            truncated,
        );
        if stop {
            *halted = true;
        }
        ToolResult {
            call_id: call.call_id.clone(),
            items,
            result: text,
            images,
            reason,
            memo,
            spill,
            duration_ms: elapsed(started),
            effects,
            stop,
        }
    }
    fn start(&self, env: &Env, call: &ToolCall, out: &Sender<Event>) {
        let _ = out.send(Event {
            session: env.session,
            element: Element::Tool(ToolEvent::Start {
                call_id: call.call_id.clone(),
                name: call.name.clone(),
                args: call.args.clone(),
                intent: call.intent.clone(),
            }),
        });
    }

    // A call refused before it runs: the live line hears it like any other result.
    fn refused(
        &self,
        env: &Env,
        call: &ToolCall,
        out: &Sender<Event>,
        why: &str,
        started: Instant,
    ) -> ToolResult {
        self.start(env, call, out);
        let items = vec![ItemOk::failed(why)];
        self.end(env, call, out, &items, why, None, started, None);
        failed(call, items, why, started, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn end(
        &self,
        env: &Env,
        call: &ToolCall,
        out: &Sender<Event>,
        items: &[ItemOk],
        result: &str,
        memo: Option<&str>,
        started: Instant,
        truncated: Option<Truncation>,
    ) {
        let _ = out.send(Event {
            session: env.session,
            element: Element::Tool(ToolEvent::End {
                call_id: call.call_id.clone(),
                items: items.to_vec(),
                result: result.to_string(),
                memo: memo.map(str::to_string),
                duration_ms: elapsed(started),
                truncated,
            }),
        });
    }
}

fn elapsed(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

// A call the user's stop kept from running: it still answers, so the batch keeps its shape.
fn interrupted(call: &ToolCall) -> ToolResult {
    let text = INTERRUPTED.to_string();
    let items = vec![ItemOk::failed(text.clone())];
    failed(call, items, text, Instant::now(), None)
}
// One finished call the loop reports; images stay empty on every failure path.
fn failed(
    call: &ToolCall,
    items: Vec<ItemOk>,
    text: impl Into<String>,
    started: Instant,
    reason: Option<String>,
) -> ToolResult {
    ToolResult {
        call_id: call.call_id.clone(),
        items,
        result: text.into(),
        images: Vec::new(),
        reason,
        memo: None,
        spill: None,
        duration_ms: elapsed(started),
        effects: Vec::new(),
        stop: false,
    }
}

// The outcomes a result carries: the tool's own items, or the one answer a single-item tool gives. A call cut short states its reason in that item's text, where the front end draws it.
fn outcomes(items: Vec<ItemOk>, reason: Option<&str>, text: &str) -> Vec<ItemOk> {
    if !items.is_empty() {
        return items;
    }
    let Some(reason) = reason else {
        return vec![ItemOk::ok()];
    };
    vec![ItemOk::failed(format!("{text}\n[{reason}]"))]
}

// Measure: too big → fold repeated noise, cut to limits, and keep the full raw text in `spill`. The two counts describe the raw text before folding or cutting.
fn measure(
    tool: &str,
    limits: Limits,
    text: String,
) -> (String, Option<Spill>, Option<Truncation>) {
    let lines = text.lines().count();
    if lines <= limits.lines && text.len() <= limits.bytes {
        return (text, None, None);
    }
    let truncated = Truncation {
        lines: lines as u64,
        bytes: text.len() as u64,
    };
    let folded = fold(&text);
    let head = visible(&folded, limits);
    let spill = Spill {
        name: tool.to_string(),
        content: text,
    };
    (head, Some(spill), Some(truncated))
}

// Collapse consecutive identical lines and repeated error/log templates before cutting.
fn fold(text: &str) -> String {
    let runs = collapse_runs(text);
    collapse_templates(&runs)
}

// Fold 3+ consecutive identical lines into the first line plus a count note.
fn collapse_runs(text: &str) -> String {
    const MIN_RUN: usize = 3;
    let mut out = String::new();
    let mut prev: Option<&str> = None;
    let mut run = 0usize;
    let flush = |out: &mut String, line: &str, count: usize| {
        if count >= MIN_RUN {
            out.push_str(line);
            out.push_str(&format!("\n... ({} identical lines folded)\n", count - 1));
        } else {
            for _ in 0..count {
                out.push_str(line);
                out.push('\n');
            }
        }
    };
    for line in text.lines() {
        if prev == Some(line) {
            run += 1;
            continue;
        }
        if let Some(p) = prev {
            flush(&mut out, p, run);
        }
        prev = Some(line);
        run = 1;
    }
    if let Some(p) = prev {
        flush(&mut out, p, run);
    }
    out
}

struct TemplateStat {
    count: usize,
    first: usize,
    second: usize,
    last: usize,
}

// Fold lines sharing the same normalized template when it appears 5+ times, keeping the first two samples, a summary line, and the last sample.
fn collapse_templates(text: &str) -> String {
    const MIN_REPEAT: usize = 5;
    let lines: Vec<&str> = text.lines().collect();
    let mut keys: Vec<Option<String>> = Vec::with_capacity(lines.len());
    let mut stats: std::collections::HashMap<String, TemplateStat> =
        std::collections::HashMap::new();

    for (idx, line) in lines.iter().enumerate() {
        let key = line_template(line);
        if let Some(ref k) = key {
            stats
                .entry(k.clone())
                .and_modify(|s| {
                    if s.count == 1 {
                        s.second = idx;
                    }
                    s.count += 1;
                    s.last = idx;
                })
                .or_insert(TemplateStat {
                    count: 1,
                    first: idx,
                    second: idx,
                    last: idx,
                });
        }
        keys.push(key);
    }

    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        let Some(ref key) = keys[idx] else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let stat = &stats[key];
        if stat.count < MIN_REPEAT {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if idx == stat.first || idx == stat.last {
            out.push_str(line);
            out.push('\n');
        } else if idx == stat.second {
            out.push_str(line);
            out.push('\n');
            out.push_str(&format!(
                "... ({} more similar lines: {})\n",
                stat.count - 3,
                key
            ));
        }
    }
    out
}

// Normalize quoted strings, hex literals, and numbers into placeholders; returns None for empty lines, summary lines, or templates too short to group safely.
fn line_template(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with("... (") {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut out = String::with_capacity(trimmed.len());
    let mut static_chars = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if (b == b'\'' || b == b'"')
            && let Some(end) = find_closing_quote(bytes, i)
        {
            out.push(b as char);
            out.push_str("<str>");
            out.push(b as char);
            i = end + 1;
            continue;
        }
        if b == b'0'
            && i + 2 < bytes.len()
            && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X')
            && bytes[i + 2].is_ascii_hexdigit()
        {
            i += 2;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            out.push_str("<hex>");
            continue;
        }
        if b.is_ascii_digit() {
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            out.push_str("<num>");
            continue;
        }
        let ch = trimmed[i..].chars().next()?;
        if !ch.is_whitespace() {
            static_chars += 1;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    (static_chars >= 4).then_some(out)
}

fn find_closing_quote(bytes: &[u8], start: usize) -> Option<usize> {
    let q = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == q {
            return Some(i);
        }
        i += 1;
    }
    None
}

// The visible part: keep full text when it fits, otherwise keep the head and last 10 lines within limits.
fn visible(text: &str, limits: Limits) -> String {
    const TAIL_LINES: usize = 10;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= limits.lines && text.len() <= limits.bytes {
        return text.trim_end_matches('\n').to_string();
    }
    if limits.lines <= TAIL_LINES + 1 || lines.len() <= TAIL_LINES {
        return take_head(&lines, limits.lines, limits.bytes).0;
    }

    let tail_budget = (limits.bytes / 5).max(1);
    let mut tail: Vec<&str> = Vec::new();
    let mut tail_bytes = 0usize;
    for line in lines.iter().rev().take(TAIL_LINES) {
        let need = line.len() + usize::from(!tail.is_empty());
        if tail_bytes + need > tail_budget {
            if tail.is_empty() {
                tail.push(&line[..line.floor_char_boundary(tail_budget)]);
                tail_bytes = tail[0].len();
            }
            break;
        }
        tail.push(line);
        tail_bytes += need;
    }
    tail.reverse();

    let head_lines = limits.lines - tail.len();
    let head_budget = limits.bytes.saturating_sub(tail_bytes + 48);
    let (head, taken) = take_head(&lines[..lines.len() - tail.len()], head_lines, head_budget);
    let omitted = lines.len().saturating_sub(taken + tail.len());

    let mut out = head;
    if omitted > 0 {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("... ({omitted} lines omitted) ..."));
    }
    if !tail.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&tail.join("\n"));
    }
    out
}

// Take whole lines from the front up to the line and byte caps; clip an oversized first line on a char boundary.
fn take_head(lines: &[&str], max_lines: usize, max_bytes: usize) -> (String, usize) {
    let mut out = String::new();
    let mut taken = 0usize;
    for line in lines.iter().take(max_lines) {
        let room = max_bytes.saturating_sub(out.len() + 1);
        if room == 0 {
            break;
        }
        if line.len() <= room {
            out.push_str(line);
            out.push('\n');
            taken += 1;
            continue;
        }
        out.push_str(&line[..line.floor_char_boundary(room)]);
        taken += 1;
        break;
    }
    (out.trim_end_matches('\n').to_string(), taken)
}
