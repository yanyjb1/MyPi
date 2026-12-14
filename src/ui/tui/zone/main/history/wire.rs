// One frame in: content to the local section, structure to its bookkeeping.

use std::path::Path;

use serde_json::{Value, json};

use super::focus::Target;
use super::live::Ask;
use super::local::content::{Block, Truncation, items_of};
use super::local::slot::{Level, Life};
use super::product::Task;
use super::zone::HistoryZone;

use crate::ui::tui::TodoFold;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::zone::{Frame, Shout, Structure, name};

// One frame, decided by its class and name.
pub(super) fn read_frame(zone: &mut HistoryZone, frame: &Frame) {
    match (frame.kind.as_str(), frame.name.as_str()) {
        ("stream", _) => read_stream(zone, frame),
        ("call", "init") => {
            // The wire orders rounds oldest first; a position is laid newest first.
            if let Some(snapshot) = frame.payload.get("structure") {
                apply_structure(zone, &Structure::of(snapshot));
            }
            if let Some(rows) = frame.payload.get("blocks") {
                take_blocks(zone, rows);
            }
            if let Some(todo) = frame.payload.get("todo") {
                take_todo(zone, todo);
            }
        }
        ("call", "blocks") => {
            if let Some(rows) = frame.payload.get("blocks") {
                take_blocks(zone, rows);
            }
        }
        ("call", "config") => read_config(zone, &frame.payload),
        ("call", "usage") => read_usage(zone, &frame.payload),
        ("local", "opened") => read_opened(zone, &frame.payload),
        _ => {}
    }
}

// The server's opening word: what the configuration had to say at load, as transcript lines.
fn read_opened(zone: &mut HistoryZone, content: &Value) {
    let Some(notices) = content.get("notices").and_then(Value::as_array) else {
        return;
    };
    for notice in notices {
        let Some(text) = notice.get("text").and_then(Value::as_str) else {
            continue;
        };
        let level = match notice.get("level").and_then(Value::as_str) {
            Some("error") => Level::Error,
            Some("warn") => Level::Warn,
            _ => Level::Info,
        };
        zone.notice(text.to_string(), level, Life::Long);
    }
}

fn read_stream(zone: &mut HistoryZone, frame: &Frame) {
    let content = &frame.payload;
    match frame.name.as_str() {
        "notice" => {
            let said = content.get("text").cloned().unwrap_or(Value::Null);
            let level = match said.get("kind").and_then(Value::as_str) {
                Some("error") => Level::Error,
                Some("warning") => Level::Warn,
                _ => Level::Info,
            };
            let life = if level == Level::Error {
                Life::Long
            } else {
                Life::Short
            };
            let text = crate::ui::tui::lang::sentence(zone.lang, &said);
            zone.notice(text, level, life);
        }
        "signal" => {
            let field = content.get("signal").and_then(Value::as_str);
            if field == Some("rewind") {
                zone.pin.clear();
                zone.tick = 0;
                // The cut rewrote the rounds: whatever a round was waiting on names rows the session no longer has, and nothing may stay exempt from the budget for them.
                zone.asking.clear();
                zone.ask_init();
            }
            if matches!(field, Some("user") | Some("mailbox")) {
                match content.get("text").and_then(Value::as_str) {
                    Some(text) => {
                        let prefix = content.get("prefix").and_then(Value::as_str);
                        let suffix = content.get("suffix").and_then(Value::as_str);
                        zone.echo(text, prefix, suffix);
                    }
                    // No words: the api read this front end as the writer, so the words are its own.
                    None => zone.shouts.push(Shout::new(name::MAILBOX, json!({}))),
                }
            }
            zone.shouts.push(Shout::new(name::SIGNAL, content.clone()));
        }
        _ => {
            if content.get("ranges").is_some() {
                let ended = content
                    .get("closed")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                if ended {
                    closed(zone, content);
                } else {
                    batch(zone, content);
                }
                return;
            }
            piece(zone, content);
        }
    }
}

// One piece: the model grows by an append, and the position it touched is marked.
fn piece(zone: &mut HistoryZone, content: &Value) {
    zone.tick += 1;
    if !zone.busy {
        zone.busy = true;
        zone.shouts
            .push(Shout::new(name::BUSY, json!({"on": true})));
    }
    let kind = content
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let text = content
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let call = content
        .get("call_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if let Some(usage) = content.get("usage").filter(|value| !value.is_null()) {
        let prompt = usage.get("prompt").and_then(Value::as_u64).unwrap_or(0);
        if prompt > 0 {
            zone.shouts.push(Shout::new(name::USAGE, json!({})));
        }
    }
    if matches!(
        kind,
        "text"
            | "thinking"
            | "arguments"
            | "tool_start"
            | "tool_progress"
            | "wake"
            | "tool_end"
    ) {
        zone.retire_short();
    }
    let touched = match kind {
        // A text piece grows its block in place: the product keeps its closed segments.
        "text" => {
            zone.thinking_ended();
            let num = zone.local.text(text);
            // A compaction summary is laid as rows, not segments, so every piece re-lays it.
            if zone.local.compacting() {
                zone.local.drop_product(num);
                Some(num)
            } else {
                None
            }
        }
        "thinking" => {
            zone.thinking_started();
            zone.local.thinking(text);
            None
        }
        "arguments" => {
            let name = content
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            Some(zone.local.arguments(call, name, text))
        }
        "boundary" => {
            zone.thinking_ended();
            zone.local.boundary();
            None
        }
        "tool_start" => {
            let name = content
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = content
                .get("args")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let intent = content.get("intent").and_then(Value::as_str);
            zone.call_started(call, intent);
            Some(zone.local.tool_start(call, name, args, intent))
        }
        "tool_progress" => Some(zone.local.tool_progress(call, text)),
        "wake" => Some(zone.local.wake(text)),
        "tool_end" => {
            let items = content.get("ok").and_then(items_of).unwrap_or_default();
            let ok = items.iter().all(|item| item.ok);
            let result = content
                .get("result")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let memo = content.get("memo").and_then(Value::as_str);
            let took = content
                .get("duration_ms")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let truncated = Truncation::of(content.get("truncated"));
            zone.call_ended(call);
            if ok {
                moved(zone, memo);
            }
            if let Some(memo) = memo {
                take_todo_memo(zone, call, memo);
            }
            Some(zone.local.tool_end(call, items, result, memo, took, truncated))
        }
        _ => None,
    };
    if let Some(num) = touched {
        zone.mark(num);
    }
    for (num, from) in zone.local.take_grown() {
        zone.grow(num, from);
    }
    zone.shouts.push(Shout::new(name::TICK, json!({})));
}

// A todo result answers with the whole list: the panel takes it.
fn take_todo_memo(zone: &mut HistoryZone, call: &str, memo: &str) {
    let name = zone
        .local
        .request_num(call)
        .and_then(|num| zone.local.block(num))
        .and_then(|block| block.name.clone());
    if name.as_deref() != Some("todo") {
        return;
    }
    let Some(items) = serde_json::from_str::<Value>(memo)
        .ok()
        .and_then(|value| value.get("items").cloned())
    else {
        return;
    };
    take_todo(zone, &items);
}

// A tool that moved the session: the cards after it relativize from the new directory.
fn moved(zone: &mut HistoryZone, memo: Option<&str>) {
    let Some(memo) = memo.and_then(|memo| serde_json::from_str::<Value>(memo).ok()) else {
        return;
    };
    if memo.get("kind").and_then(Value::as_str) != Some("cwd") {
        return;
    }
    let Some(path) = memo.get("path").and_then(Value::as_str) else {
        return;
    };
    zone.cwd.clear();
    zone.cwd.push_str(path);
    zone.shouts.push(Shout::new(
        name::CWD,
        json!({"path": path, "temporary": true}),
    ));
}

// One batch of a running turn is stored: the running blocks take the receipt's ids in place, and nothing else about the round changes until the receipt that ends it.
fn batch(zone: &mut HistoryZone, content: &Value) {
    zone.retire_short();
    let ranges = content
        .get("ranges")
        .and_then(ranges_of)
        .unwrap_or_default();
    if ranges.is_empty() {
        return;
    }
    if let Some(turn) = content.get("turn").and_then(Value::as_i64) {
        zone.structure.update(Some(turn), &ranges, false);
    }
    // A batch the running region does not line up with is left for the receipt that ends the round, which owns the refetch.
    let failed = zone.local.has_running_failure();
    if !zone.local.adopt(&ranges) {
        return;
    }
    // A call that did not finish cleanly states why in the stored row, not in the stream, so the rows are read back once the running blocks have their ids.
    if failed {
        ask_blocks(zone, &ranges);
    }
}

// A round closed: the running blocks take their numbers in place, or the receipt renumbers the round.
fn closed(zone: &mut HistoryZone, content: &Value) {
    zone.retire_short();
    let ranges = content
        .get("ranges")
        .and_then(ranges_of)
        .unwrap_or_default();
    // The receipt is the whole round: its own structure, read here and nowhere else.
    if let Some(turn) = content.get("turn").and_then(Value::as_i64) {
        let marked = content
            .get("compact")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        zone.structure.update(Some(turn), &ranges, marked);
    }
    let failed = zone.local.has_running_failure();
    if zone.local.adopt(&ranges) {
        if failed {
            ask_blocks(zone, &ranges);
        }
    } else {
        // The running round does not line up with the receipt: the running blocks become tombstones, the receipt's rows are reserved at the newest end and fetched.
        zone.local.discard_running();
        zone.run.clear();
        zone.local.reserve(&ranges);
        ask_blocks(zone, &ranges);
    }
    zone.ask_init();
    let compact = content
        .get("compact")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    zone.pin.clear();
    zone.compact_closed(compact, &ranges);
    // The receipt is the fact: the round is over, so the idle call goes out whether or not this zone ever saw a piece.
    zone.busy = false;
    zone.shouts
        .push(Shout::new(name::BUSY, json!({"on": false})));
    // The round is over: what it held in the running region is content and cards, and this is the one wide moment a turn gives to hand the heap's idle pages back.
    crate::platform::mem::reclaim();
}

// Ask for a receipt's rows. One round is one request: its rows arrive together, so the adopt it feeds is one event. Every range asked for is noted so the draw does not ask again.
fn ask_blocks(zone: &mut HistoryZone, ranges: &[[i64; 2]]) {
    if ranges.is_empty() {
        return;
    }
    for range in ranges {
        zone.asking.insert(*range);
    }
    zone.want_blocks(ranges);
}

// Decode a `blocks` array: every row carries its id and takes the slot that id owns.
fn take_blocks(zone: &mut HistoryZone, rows: &Value) {
    let Some(items) = rows.as_array() else {
        return;
    };
    for row in items {
        let Some(block) = Block::of(row) else {
            continue;
        };
        let id = block.id;
        let absent = !zone.local.has(id);
        let differs = zone.local.differs(&block);
        zone.local.put(block);
        if absent || differs {
            for num in zone.local.exchange(id).into_iter().flatten() {
                zone.local.drop_product(num);
                zone.forget(num);
            }
        }
    }
    // A range whose blocks are all in hand is no longer waiting: it stops exempting content.
    zone.asking
        .retain(|[lo, hi]| !(*lo..=*hi).all(|id| zone.local.has(id)));
    zone.settle_focus();
}

// The context figure. Every asker of `usage` reads the same session, so any answer settles it; what the ask was for decides which end of a compaction it names.
fn read_usage(zone: &mut HistoryZone, content: &Value) {
    let Some(ask) = zone.ask.take() else {
        return;
    };
    let context = content.get("context").and_then(Value::as_u64);
    // Only the gauge's estimate is a compaction's aftermath; an exact prompt is somebody's request.
    let estimated = content
        .get("estimated")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let aftermath = if estimated { context } else { None };
    match ask {
        Ask::Before => zone.before = context,
        Ask::After => {
            zone.after = aftermath;
            let blocks = std::mem::take(&mut zone.awaiting);
            zone.local.set_after(&blocks, aftermath);
            zone.local.drop_products();
            zone.run.clear();
        }
        Ask::Attach => {
            zone.after = aftermath;
            zone.stamp_structure();
            zone.local.drop_products();
            zone.run.clear();
        }
    }
}

// The checklist, as one flat list.
fn take_todo(zone: &mut HistoryZone, value: &Value) {
    if value.is_null() {
        zone.todo.clear();
        zone.todo_panel.changed();
        return;
    }
    let Some(items) = value.as_array() else {
        return;
    };
    zone.todo = items
        .iter()
        .filter_map(|item| {
            Some(Task {
                text: item.get("text")?.as_str()?.to_string(),
                done: item.get("done").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect();
    zone.todo_panel.changed();
}

// One config answer: the keys this zone reads.
fn read_config(zone: &mut HistoryZone, content: &Value) {
    let Some(key) = content.get("key").and_then(Value::as_str) else {
        return;
    };
    let number = content.get("value").and_then(Value::as_u64);
    match key {
        Lang::KEY => {
            if let Some(lang) = content
                .get("value")
                .and_then(Value::as_str)
                .and_then(Lang::parse)
            {
                zone.lang = lang;
                zone.local.drop_products();
                zone.run.clear();
            }
        }
        "config.ui.tui.zone.main.history.focusLine" => {
            if let Some(n) = number {
                zone.focus_line = usize::try_from(n).unwrap_or(usize::MAX);
            }
        }
        "config.ui.tui.theme.syntax" => {
            if let Some(path) = content.get("value").and_then(Value::as_str) {
                zone.syntax = Syntax::load(Path::new(path));
                zone.local.drop_products();
                zone.run.clear();
            }
        }
        "config.ui.tui.zone.main.history.cardFoldBudget" => {
            if let Some(n) = number {
                zone.fold = (n as usize).max(3);
                zone.local.drop_products();
                zone.run.clear();
            }
        }
        "config.ui.tui.zone.main.history.cacheMargin" => {
            if let Some(n) = number {
                zone.margin = (n as usize).max(1);
            }
        }
        "config.ui.tui.zone.main.history.scrollHeight" => {
            if let Some(n) = number {
                zone.scroll_height = (n as usize).max(1);
            }
        }
        "config.ui.tui.zone.main.history.overscan" => {
            if let Some(n) = number {
                zone.overscan = n as usize;
            }
        }
        "config.ui.tui.zone.main.history.todoFold" => {
            if let Some(value) = content.get("value") {
                zone.todo_fold = match value {
                    Value::Bool(on) => TodoFold::On(*on),
                    Value::Number(n) => TodoFold::Capped(n.as_u64().unwrap_or(0) as usize),
                    _ => zone.todo_fold,
                };
                zone.todo_panel.changed();
            }
        }
        _ => {}
    }
}

// The structural window arrived.
pub(super) fn apply_structure(zone: &mut HistoryZone, snapshot: &Structure) {
    zone.settle_dirty();
    zone.structure = snapshot.clone();
    let empty = zone.structure.turns().next().is_none();
    if zone.needs_layout && !empty {
        zone.needs_layout = false;
        // A section that already holds this session's own blocks was laid out by its receipts.
        if !zone.local.has_now() {
            lay_out(zone);
        }
    } else if !zone.needs_layout {
        drop_unowned(zone);
    }
    zone.stamp_structure();
    drop_stale_focus(zone);
    zone.settle_focus();
    zone.ensure_around();
}

// A snapshot is authoritative: a block it does not own cannot be focused.
fn drop_stale_focus(zone: &mut HistoryZone) {
    let stale = match zone.pending_focus {
        Some(Target::Block { id, .. }) => !zone.structure.owns(id),
        Some(Target::Round(turn)) => !zone.structure.turns().any(|round| round.id == turn),
        Some(Target::Position { num, .. }) => zone.local.slot(num).is_none(),
        Some(Target::Running) | None => false,
    };
    if stale {
        zone.pending_focus = None;
    }
}

// Lay the whole structure out as the past, newest block at -1.
fn lay_out(zone: &mut HistoryZone) {
    if zone.structure.turns().next().is_none() {
        return;
    }
    let mut ids: Vec<i64> = Vec::new();
    for turn in zone.structure.turns().rev() {
        for [lo, hi] in &turn.ranges {
            ids.extend(*lo..=*hi);
        }
    }
    zone.local.clear();
    zone.run.clear();
    for id in ids {
        zone.local.append_older(id);
    }
    zone.range.follow();
}

// Slots whose blocks the conversation no longer owns go dark, and their content with them.
fn drop_unowned(zone: &mut HistoryZone) {
    let gone = zone.local.unowned(|id| zone.structure.owns(id));
    for num in &gone {
        zone.local.dead(*num);
    }
    if gone.is_empty() {
        return;
    }
    zone.run.clear();
    zone.local.drop_products();
}

// A frame's ranges: `[[lo, hi], …]`.
fn ranges_of(value: &Value) -> Option<Vec<[i64; 2]>> {
    let mut out = Vec::new();
    for item in value.as_array()? {
        let pair = item.as_array()?;
        if pair.len() != 2 {
            return None;
        }
        out.push([pair[0].as_i64()?, pair[1].as_i64()?]);
    }
    Some(out)
}
