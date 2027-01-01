// One frame in: the stream assembled, content into the sequence, structure into its bookkeeping.

use std::path::Path;

use serde_json::{Value, json};

use super::Val;
use super::focus::Target;
use super::live::Ask;
use super::local::content::{Block, Kind, Truncation, items_of};
use super::local::sequence::Seq;
use super::local::slot::{Level, Life};
use super::prefetch::Start;
use super::product::{Task, grow, paint_spans};
use super::zone::HistoryZone;

use super::super::cue::FromHistory;
use crate::ui::session::ranges_of;
use crate::ui::tui::TodoFold;
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Syntax;
use crate::ui::tui::zone::{Frame, Structure};

// The block this text or thought keeps appending to; a new one takes the newest end.
pub(super) fn open_block(seq: &mut Seq, kind: Kind) -> i64 {
    if let Some(num) = seq.open_slot(kind) {
        return num;
    }
    let num = seq.append_running(Block::stream(kind));
    seq.set_open(Some(num));
    num
}

// One text piece lands in the open block of its kind; the answer names the piece its product grows from.
fn piece(seq: &mut Seq, kind: Kind, text: &str) -> (i64, Option<usize>) {
    let num = open_block(seq, kind);
    if let Some(block) = seq.block_mut(num)
        && let Some(body) = block.text.as_mut()
    {
        body.push_str(text);
    }
    let grown = seq
        .block(num)
        .and_then(|block| block.text.clone())
        .and_then(|body| seq.at_mut(num).and_then(|slot| grow(slot, &body)));
    (num, grown)
}

// The position one call's half sits on; a half that is not there yet opens at the newest end.
fn open_call(seq: &mut Seq, call: &str, kind: Kind) -> i64 {
    let side = usize::from(kind == Kind::ToolResult);
    if let Some(num) = seq.halves(call)[side] {
        return num;
    }
    let mut block = Block::blank(kind, Some(call));
    if side == 1 {
        block.result = Some(String::new());
    }
    seq.append_running(block)
}

// A block a frame is still filling, when the slot holds one.
fn fill(zone: &mut HistoryZone, num: i64, f: impl FnOnce(&mut Block)) {
    if let Some(block) = zone.seq.block_mut(num) {
        f(block);
    }
}

// The receipt's ids, as one flat list.
pub(super) fn ids_of(ranges: &[[i64; 2]]) -> Vec<i64> {
    ranges.iter().flat_map(|[lo, hi]| *lo..=*hi).collect()
}

// A round that never lined up: every id-less block becomes a tombstone, keeping its number.
fn discard_running(seq: &mut Seq) {
    let run: Vec<i64> = (0..seq.len()).filter(|num| seq.running(*num)).collect();
    for num in run {
        seq.dead(num);
    }
    seq.set_open(None);
}

// The running blocks take the receipt's ids in place; `false` when the two do not line up.
fn adopt(seq: &mut Seq, ranges: &[[i64; 2]]) -> bool {
    let ids: Vec<i64> = ids_of(ranges)
        .into_iter()
        .filter(|id| seq.num_of(*id).is_none())
        .collect();
    let run: Vec<i64> = (0..seq.len()).filter(|num| seq.running(*num)).collect();
    if ids.len() != run.len() {
        return false;
    }
    for (num, id) in run.into_iter().zip(ids) {
        if let Some(block) = seq.block_mut(num) {
            block.id = id;
        }
        seq.renumber(num, id);
    }
    seq.set_open(None);
    true
}

// The receipt's own numbering: a position per id, in range order, content still to come.
fn reserve(seq: &mut Seq, ranges: &[[i64; 2]]) {
    for id in ids_of(ranges) {
        if seq.num_of(id).is_none() {
            seq.hold(id);
        }
    }
}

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
        ("subscribe", "submit") => read_submit(zone, &frame.payload),
        _ => {}
    }
}

// The submit's reply carries the prefix and suffix the server expanded; fill the waiting user block.
fn read_submit(zone: &mut HistoryZone, content: &Value) {
    if content.get("error").is_some() {
        return;
    }
    let prefix = content.opt_str("prefix");
    let suffix = content.opt_str("suffix");
    if prefix.is_none() && suffix.is_none() {
        return;
    }
    if let Some(num) = zone.seq.newest()
        && zone.seq.running(num)
        && let Some(block) = zone.seq.block_mut(num)
        && block.kind == Kind::User
    {
        if block.prefix.is_none() {
            block.prefix = prefix.map(str::to_string);
        }
        if block.suffix.is_none() {
            block.suffix = suffix.map(str::to_string);
        }
        zone.mark(num);
    }
}

// The server's opening word: what the configuration had to say at load, as transcript lines.
fn read_opened(zone: &mut HistoryZone, content: &Value) {
    for notice in content.arr("notices") {
        let Some(text) = notice.opt_str("text") else {
            continue;
        };
        let level = notice.opt_str("level").map_or(Level::Info, Level::of);
        zone.notice(text.to_string(), level, Life::Long);
    }
}

fn read_stream(zone: &mut HistoryZone, frame: &Frame) {
    let content = &frame.payload;
    match frame.name.as_str() {
        "notice" => {
            let said = content.get("text").cloned().unwrap_or(Value::Null);
            let level = said.opt_str("kind").map_or(Level::Info, Level::of);
            let life = if level == Level::Error {
                Life::Long
            } else {
                Life::Short
            };
            let text = crate::ui::tui::lang::sentence(zone.lang, &said);
            zone.notice(text, level, life);
        }
        "signal" => read_signal(zone, content),
        _ => {
            if frame.name == "compact" && !zone.seq.compacting {
                zone.compact_started();
            }
            if content.get("ranges").is_some() {
                let ended = content
                    .get("closed")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                receipt(zone, content, ended);
                return;
            }
            if let Some(num) = read_piece(zone, content) {
                zone.mark(num);
            }
            zone.cues.push(FromHistory::Tick);
        }
    }
}

// One signal: a cut of the rounds, words this front end wrote, or a note to the zones after it.
fn read_signal(zone: &mut HistoryZone, content: &Value) {
    let field = content.opt_str("signal");
    if field == Some("compact") {
        zone.compact_started();
    }
    if field == Some("rewind") {
        zone.pin.clear();
        zone.tick = 0;
        // The cut rewrote the rounds: whatever a round was waiting on names rows the session no longer has, and nothing may stay exempt from the budget for them.
        zone.asking.clear();
        zone.ask("init", json!({}));
    }
    if matches!(field, Some("user") | Some("mailbox")) {
        match content.opt_str("text") {
            Some(text) => zone.echo(text, content.opt_str("prefix"), content.opt_str("suffix")),
            // No words: the api read this front end as the writer, so the words are its own and only the lead and tail come back with them.
            None => zone.cues.push(FromHistory::Mailbox {
                prefix: content.opt_str("prefix").map(str::to_string),
                suffix: content.opt_str("suffix").map(str::to_string),
            }),
        }
    }
}

// One piece: the model grows by an append, and the position it touched is marked.
fn read_piece(zone: &mut HistoryZone, content: &Value) -> Option<i64> {
    zone.tick += 1;
    if !zone.busy {
        zone.busy = true;
        zone.cues.push(FromHistory::Busy(true));
    }
    let kind = content.str("kind");
    let text = content.str("text");
    let call = content.str("call_id");
    if let Some(usage) = content.get("usage").filter(|value| !value.is_null())
        && usage.u64("prompt").unwrap_or(0) > 0
    {
        zone.cues.push(FromHistory::Usage);
    }
    if matches!(
        kind,
        "text" | "thinking" | "arguments" | "tool_start" | "tool_progress" | "wake" | "tool_end"
    ) {
        zone.retire_short();
    }
    match kind {
        // A text or thought piece grows its block in place: the product keeps its closed segments.
        "text" => {
            zone.thinking_ended();
            let (num, grown) = piece(&mut zone.seq, Kind::Assistant, text);
            // A compaction summary is laid as rows, not segments, so every piece re-lays it.
            if zone.seq.compacting {
                return Some(num);
            }
            if let Some(from) = grown {
                zone.grow(num, from);
            }
            None
        }
        "thinking" => {
            zone.thinking_started();
            let (num, grown) = piece(&mut zone.seq, Kind::Reasoning, text);
            if let Some(from) = grown {
                zone.grow(num, from);
            }
            None
        }
        "spans" => {
            let block_kind = match content.str("target") {
                "thinking" => Kind::Reasoning,
                _ => Kind::Assistant,
            };
            let num = zone.seq.open_slot(block_kind)?;
            let from = zone
                .seq
                .at_mut(num)
                .and_then(|slot| paint_spans(slot, content, &zone.syntax))?;
            zone.grow(num, from);
            None
        }
        "arguments" => {
            let num = open_call(&mut zone.seq, call, Kind::ToolRequest);
            let name = content.str("name");
            fill(zone, num, |block| {
                if !name.is_empty() && block.name.as_deref().is_none_or(str::is_empty) {
                    block.name = Some(name.to_string());
                }
                block.args.get_or_insert_default().push_str(text);
            });
            Some(num)
        }
        "boundary" => {
            zone.thinking_ended();
            zone.seq.set_open(None);
            None
        }
        "tool_start" => {
            let intent = content.opt_str("intent");
            zone.call_started(call, intent);
            let num = open_call(&mut zone.seq, call, Kind::ToolRequest);
            fill(zone, num, |block| {
                block.name = Some(content.str("name").to_string());
                block.args = Some(content.str("args").to_string());
                block.intent = intent.map(str::to_string);
            });
            Some(num)
        }
        "tool_progress" => {
            let num = open_call(&mut zone.seq, call, Kind::ToolResult);
            fill(zone, num, |block| {
                block.result.get_or_insert_default().push_str(text);
            });
            Some(num)
        }
        "wake" => Some(zone.seq.append_running(Block::line(Kind::Wake, text))),
        "tool_end" => {
            let items = content.get("ok").and_then(items_of).unwrap_or_default();
            let ok = items.iter().all(|item| item.ok);
            let memo = content.opt_str("memo");
            let truncated = Truncation::of(content.get("truncated"));
            let took = content.i64("duration_ms").unwrap_or(0);
            zone.call_ended(call);
            if ok {
                moved(zone, memo);
            }
            if let Some(memo) = memo {
                take_todo_memo(zone, call, memo);
            }
            let num = open_call(&mut zone.seq, call, Kind::ToolResult);
            fill(zone, num, |block| {
                block.ok = Some(items);
                block.result = Some(content.str("result").to_string());
                block.memo = memo.map(str::to_string);
                block.duration_ms = took;
                block.truncated = truncated;
            });
            Some(num)
        }
        _ => None,
    }
}

// A todo result answers with the whole list: the panel takes it.
fn take_todo_memo(zone: &mut HistoryZone, call: &str, memo: &str) {
    let name = zone.seq.halves(call)[0]
        .and_then(|num| zone.seq.block(num))
        .and_then(|block| block.name.clone());
    if name.as_deref() != Some("todo") {
        return;
    }
    if let Some(items) = serde_json::from_str::<Value>(memo)
        .ok()
        .and_then(|value| value.get("items").cloned())
    {
        take_todo(zone, &items);
    }
}

// A tool that moved the session: the cards after it relativize from the new directory.
fn moved(zone: &mut HistoryZone, memo: Option<&str>) {
    let Some(memo) = memo.and_then(|memo| serde_json::from_str::<Value>(memo).ok()) else {
        return;
    };
    if memo.opt_str("kind") != Some("cwd") {
        return;
    }
    let Some(path) = memo.opt_str("path") else {
        return;
    };
    zone.cwd.clear();
    zone.cwd.push_str(path);
    zone.cues.push(FromHistory::Cwd {
        path: path.to_string(),
        temporary: true,
    });
}

// One receipt of the running turn: `ended` closes the round, otherwise a batch only takes its ids.
fn receipt(zone: &mut HistoryZone, content: &Value, ended: bool) {
    zone.retire_short();
    let ranges = content
        .get("ranges")
        .and_then(ranges_of)
        .unwrap_or_default();
    if !ended && ranges.is_empty() {
        return;
    }
    let compact = ended && content.bool("compact");
    if let Some(turn) = content.i64("turn") {
        zone.structure.update(Some(turn), &ranges, compact);
    }
    // A call that did not finish cleanly states why in the stored row, not in the stream, so the rows are read back once the running blocks have their ids.
    let failed = zone.seq.has_running_failure();
    if adopt(&mut zone.seq, &ranges) {
        if failed {
            ask_blocks(zone, &ranges);
        }
    } else if !ended {
        // A batch the running region does not line up with is left for the receipt that ends the round, which owns the refetch.
        return;
    } else {
        // The running round does not line up with the receipt: the running blocks become tombstones, the receipt's rows are reserved at the newest end and fetched.
        discard_running(&mut zone.seq);
        zone.run.clear();
        reserve(&mut zone.seq, &ranges);
        ask_blocks(zone, &ranges);
    }
    if !ended {
        return;
    }
    zone.ask("init", json!({}));
    zone.pin.clear();
    zone.compact_closed(compact, &ranges);
    // The receipt is the fact: the round is over, so the idle call goes out whether or not this zone ever saw a piece.
    zone.busy = false;
    zone.cues.push(FromHistory::Busy(false));
    // The round is over: what it held in the running region is content and cards, and this is the one wide moment a turn gives to hand the heap's idle pages back.
    crate::platform::mem::reclaim();
}

// Ask for a receipt's rows. One round is one request: its rows arrive together, so the adopt it feeds is one event. Every range asked for is noted so the draw does not ask again.
fn ask_blocks(zone: &mut HistoryZone, ranges: &[[i64; 2]]) {
    if ranges.is_empty() {
        return;
    }
    zone.asking.extend(ranges.iter().copied());
    zone.ask("blocks", json!({"ranges": ranges}));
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
        let call = block.call_id.clone();
        // The slot kept none of it, or kept a different answer: either way its cards go.
        let stale = !zone.seq.has(id) || zone.seq.differs(&block);
        zone.seq.put(block);
        if stale {
            let targets = match call.as_deref() {
                Some(call) => zone.seq.halves(call),
                None => [zone.seq.num_of(id), None],
            };
            for num in targets.into_iter().flatten() {
                zone.seq.set_product(num, None);
                zone.mark(num);
            }
        }
    }
    // A range whose blocks are all in hand is no longer waiting: it stops exempting content.
    zone.asking.retain(|range| !zone.seq.has_range(*range));
    zone.settle_focus();
}

// The context figure. Every asker of `usage` reads the same session, so any answer settles it; what the ask was for decides which end of a compaction it names.
fn read_usage(zone: &mut HistoryZone, content: &Value) {
    let Some(ask) = zone.ask.take() else {
        return;
    };
    let context = content.u64("context");
    // Only the gauge's estimate is a compaction's aftermath; an exact prompt is somebody's request.
    let aftermath = content.bool("estimated").then_some(context).flatten();
    match ask {
        Ask::Before => zone.before = context,
        Ask::After => {
            zone.after = aftermath;
            let blocks = std::mem::take(&mut zone.awaiting);
            zone.seq.mark_after(&blocks, aftermath);
            zone.reflow();
        }
        Ask::Attach => {
            zone.after = aftermath;
            zone.stamp_structure();
            zone.reflow();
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
                text: item.opt_str("text")?.to_string(),
                done: item.bool("done"),
            })
        })
        .collect();
    zone.todo_panel.changed();
}

// One config answer: the keys this zone reads.
fn read_config(zone: &mut HistoryZone, content: &Value) {
    let Some(key) = content.opt_str("key") else {
        return;
    };
    let value = content.get("value");
    let number = value.and_then(Value::as_u64).map(|n| n as usize);
    let text = value.and_then(Value::as_str);
    let mut reflow = false;
    match key {
        Lang::KEY => {
            if let Some(lang) = text.and_then(Lang::parse) {
                zone.lang = lang;
                reflow = true;
            }
        }
        "config.ui.tui.theme.syntax" => {
            if let Some(path) = text {
                zone.syntax = Syntax::load(Path::new(path));
                reflow = true;
            }
        }
        "config.ui.tui.zone.main.history.focusLine" => {
            zone.focus_line = number.unwrap_or(zone.focus_line);
        }
        "config.ui.tui.zone.main.history.cardFoldBudget" => {
            if let Some(n) = number {
                zone.fold = n.max(3);
                reflow = true;
            }
        }
        "config.ui.tui.zone.main.history.cacheMargin" => {
            zone.margin = number.map_or(zone.margin, |n| n.max(1));
        }
        "config.ui.tui.zone.main.history.scrollHeight" => {
            zone.scroll_height = number.map_or(zone.scroll_height, |n| n.max(1));
        }
        "config.ui.tui.zone.main.history.overscan" => {
            zone.overscan = number.map_or(zone.overscan, |n| n);
        }
        "config.ui.tui.zone.main.history.todoFold" => {
            if let Some(value) = value {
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
    if reflow {
        zone.reflow();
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
        if !zone.seq.has_now() {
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
        Some(Target::Round(turn)) => zone.structure.round(turn).is_none(),
        Some(Target::Position { num, .. }) => zone.seq.at(num).is_none(),
        Some(Target::Running) | None => false,
    };
    if stale {
        zone.pending_focus = None;
    }
}

// Lay the whole structure out as the past, oldest first.
fn lay_out(zone: &mut HistoryZone) {
    let ranges: Vec<[i64; 2]> = zone
        .structure
        .turns()
        .rev()
        .flat_map(|turn| turn.ranges.iter().copied())
        .collect();
    if ranges.is_empty() {
        return;
    }
    zone.seq.clear();
    zone.run.clear();
    reserve(&mut zone.seq, &ranges);
    zone.start = Start::Latest;
}

// Slots whose blocks the conversation no longer owns go dark, and their content with them.
fn drop_unowned(zone: &mut HistoryZone) {
    let gone = zone.seq.unowned(|id| zone.structure.owns(id));
    for num in &gone {
        zone.seq.dead(*num);
    }
    if gone.is_empty() {
        return;
    }
    zone.reflow();
}
