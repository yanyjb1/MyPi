// The lap cycle: ask, run the batch, take the mailboxes, settle.

use std::sync::Arc;

use anyhow::Result;

use super::effects;
use crate::ipc::contract::Text;
use crate::server::agent::contract::live::{Element, Notice, Stream};
use crate::server::agent::contract::types::{History, Stop, ToolResult as Reported};
use crate::server::agent::r#loop::pen::{self, Pen};
use crate::server::agent::r#loop::session::book::{Inner, Retention};
use crate::server::agent::r#loop::session::handle::Handle;
use crate::server::agent::request::contract::{CallContext, CompactInput, LapInput, ResultsInput};
use crate::server::agent::tools::contract::output::ToolResult;
use crate::server::agent::tools::contract::view::Source;
use crate::server::storage::BlockKind;

// Which machine a turn runs.
#[derive(Clone)]
pub enum Mode {
    Normal,
    Compact {
        retention: Option<Retention>,
        // Rendered when the round opened; the same text the round's own block holds.
        instruction: String,
    },
}

pub(crate) fn run(
    inner: &Arc<Inner>,
    handle: &Arc<Handle>,
    turn: i64,
    mode: Mode,
    first_turn: bool,
    closed: &mut Option<Element>,
    last_prompt: &mut Option<u64>,
) -> Result<Stop> {
    let transcript = handle.transcript().clone();
    let history: Arc<dyn History> = transcript.clone();
    if let Mode::Compact {
        retention,
        instruction,
    } = mode
    {
        let config = handle.config();
        let reply = match inner.ask.compact(CompactInput {
            ctx: call_ctx(inner, handle, &history, &config),
            turn,
            retention,
            instruction: instruction.clone(),
        }) {
            Ok(reply) => reply,
            Err(e) => return finish_err(inner, handle, turn, None, e, "compaction_failed", closed),
        };
        let usage = reply.usage;
        // One submission: the summary, the rounds it kept, and the mark that makes this round the history's start; a compaction that broke above leaves the list exactly as it found it.
        pen::turn::land_compaction(
            &inner.writer,
            handle.id,
            turn,
            instruction,
            reply.text,
            usage,
            &reply.borrows,
        )?;
        // The window this compaction opened is a new context: its own words are minted again.
        handle.headers.renew_compact();
        // The conversation no longer holds what the reads showed: a module card may come again.
        handle.env().seen.clear();
        transcript.reload()?;
        crate::platform::mem::reclaim();
        *closed = settle(inner, handle, turn, Stop::Model, None)?;
        return Ok(Stop::Model);
    }

    let mut baseline = None;
    let mut pen: Option<Arc<Pen>> = None;
    let outcome = laps(
        inner,
        handle,
        turn,
        &history,
        &transcript,
        &mut baseline,
        &mut pen,
        first_turn,
        last_prompt,
    );
    match outcome {
        Ok(stop) => {
            *closed = settle(inner, handle, turn, stop, baseline)?;
            Ok(stop)
        }
        Err(e) => {
            keep_blocks(pen, turn, handle);
            finish_err(inner, handle, turn, baseline, e, "turn_broke", closed)
        }
    }
}

fn call_ctx(
    inner: &Inner,
    handle: &Handle,
    history: &Arc<dyn History>,
    config: &super::super::session::config::Config,
) -> CallContext {
    CallContext {
        session: handle.id,
        history: history.clone(),
        transport: config.transport(),
        system: config.system.clone(),
        tools_json: config.tools_json.clone(),
        stop: handle.stop.clone(),
        link: handle.link.clone(),
        headers: handle.headers.clone(),
        live: inner.out.clone(),
        effort: config.effort,
        sampling: config.sampling,
    }
}

// Close one turn in storage and build its closing receipt; the caller emits it only after `handle.busy` is cleared (or right before opening a follow-up turn on the same thread) so a front end reacting to `closed: true` never hits `already in a turn`.
fn settle(
    inner: &Arc<Inner>,
    handle: &Handle,
    turn: i64,
    stop: Stop,
    baseline: Option<u64>,
) -> Result<Option<Element>> {
    let Some(piece) = pen::turn::settle(&inner.writer, turn, stop, baseline, handle.meta())? else {
        return Ok(None);
    };
    Ok(Some(Element::Structure {
        turn: piece.turn,
        ranges: piece.ranges,
        compact: piece.compact,
        closed: true,
    }))
}

// One turn's laps. Every early return lands here; the caller owns the settle.
fn laps(
    inner: &Arc<Inner>,
    handle: &Arc<Handle>,
    turn: i64,
    history: &Arc<dyn History>,
    transcript: &Arc<super::super::session::history::Transcript>,
    baseline: &mut Option<u64>,
    pen: &mut Option<Arc<Pen>>,
    first_turn: bool,
    last_prompt: &mut Option<u64>,
) -> Result<Stop> {
    let child = inner.source.child(handle.id);
    let mut rounds: usize = 0;
    let mut first_lap = true;

    loop {
        if handle.stop.is_stopped() {
            return Ok(Stop::User);
        }
        // The blocking point: the last request has returned, so whatever the boxes hold is taken into this turn before the next request goes out.
        take_mail(inner, handle, turn, transcript)?;
        if inner
            .settings
            .max_tool_rounds
            .is_some_and(|max| rounds >= max)
        {
            return Ok(Stop::Fence);
        }

        let blocks = Arc::new(Pen::new(inner.writer.clone(), turn));
        *pen = Some(blocks.clone());
        // The session's request side, as it stands now: a switch mid-turn lands next lap.
        let config = handle.config();
        let lap = inner.ask.lap(LapInput {
            ctx: call_ctx(inner, handle, history, &config),
            blocks: blocks.clone(),
        })?;
        *last_prompt = Some(lap.usage.prompt);
        if first_lap && first_turn {
            *baseline = Some(lap.usage.prompt);
        }
        first_lap = false;

        if lap.calls.is_empty() {
            let (_, landed_blocks) = blocks.flush()?;
            transcript.append(turn, landed_blocks)?;
            // An interrupted lap must settle as `Stop::User` without draining the mailbox, so the scheduler opens a fresh turn for any queued letter.
            if lap.stop == Stop::User || handle.stop.is_stopped() {
                return Ok(Stop::User);
            }
            // A turn is over only when the model asked for nothing and both boxes are empty; what landed while this lap ran is taken here, and gets a lap of its own.
            if take_mail(inner, handle, turn, transcript)? {
                batch(inner, handle, turn);
                continue;
            }
            if let Some(text) = child.as_ref().and_then(|child| child.nag()) {
                let (block_id, msg) = pen::turn::append(
                    &inner.writer,
                    turn,
                    BlockKind::User,
                    None,
                    text.to_string(),
                    None,
                )?;
                transcript.append_user(turn, block_id, msg);
                batch(inner, handle, turn);
                continue;
            }
            return Ok(lap.stop);
        }

        let calls = lap.calls.clone();
        let mut env = handle.env();
        let results = inner.batch.run(&mut env, &calls, inner.out.clone())?;
        drop(env);
        // Calls the stop cut off never ran: their request blocks leave no trace.
        let unanswered: std::collections::BTreeSet<String> = lap
            .calls
            .iter()
            .filter(|call| !results.iter().any(|run| run.call_id == call.call_id))
            .map(|call| call.call_id.clone())
            .collect();
        blocks.drop_calls(&unanswered);
        let (children, deletes) =
            effects::collect(inner, &blocks, &results, &config, handle.env().vision)?;
        let stopped = results.iter().any(|result| result.stop);
        let reported = ResultsInput {
            session: handle.id,
            history: history.clone(),
            calls: lap.calls.clone(),
            results: results.into_iter().map(report).collect(),
        };
        inner.ask.results(reported, &*blocks)?;
        let (landed, landed_blocks) = blocks.flush()?;
        transcript.append(turn, landed_blocks)?;
        effects::spawn_children(inner, handle, &config, &landed, children)?;
        if !deletes.is_empty() {
            pen::effect::apply(&inner.writer, &inner.reader, handle.id, &deletes)?;
        }
        if stopped {
            return Ok(Stop::Finished);
        }
        // The batch is stored and the turn goes on: its receipt hands those rows over before the next lap adds more.
        batch(inner, handle, turn);
        rounds += 1;
    }
}

// A receipt the loop could not read is dropped: the turn's own settle still says where it stands, and a read error here must not fail a turn that is running fine.
fn batch(inner: &Arc<Inner>, handle: &Handle, turn: i64) {
    let Ok(reader) = inner.reader.reader() else {
        return;
    };
    let Ok(ranges) = reader.turn_ranges(turn) else {
        return;
    };
    drop(reader);
    inner.emit(
        handle.id,
        Element::Structure {
            turn,
            ranges,
            compact: false,
            closed: false,
        },
    );
}

// Keep what a dead lap already produced: the stored turn matches what the front end showed.
fn keep_blocks(pen: Option<Arc<Pen>>, turn: i64, handle: &Handle) {
    let Some(pen) = pen else {
        return;
    };
    match pen.flush() {
        Ok((_, blocks)) => {
            if let Err(e) = handle.transcript().append(turn, blocks) {
                crate::platform::log::error(
                    "loop",
                    format!(
                        "session {}: a dead lap's blocks were not cached: {e:#}",
                        handle.id
                    ),
                );
            }
        }
        Err(e) => crate::platform::log::error(
            "loop",
            format!(
                "session {}: a dead lap's blocks were not stored: {e:#}",
                handle.id
            ),
        ),
    }
}

// One finished call, as the request half takes it.
fn report(result: ToolResult) -> Reported {
    Reported {
        call_id: result.call_id,
        items: result.items,
        result: result.result,
        images: result.images,
        reason: result.reason,
        memo: result.memo,
        spill: result.spill,
        duration_ms: result.duration_ms,
    }
}

// The user stopped this turn: no notice, no error text, settled as interrupted.
fn stopped(handle: &Handle, why: &anyhow::Error) -> bool {
    if handle.stop.is_stopped() {
        return true;
    }
    matches!(
        why.downcast_ref::<crate::server::agent::request::retry::Failure>(),
        Some(crate::server::agent::request::retry::Failure::Cancelled)
    )
}

// One round died or was stopped by the user.
fn finish_err(
    inner: &Arc<Inner>,
    handle: &Handle,
    turn: i64,
    baseline: Option<u64>,
    why: anyhow::Error,
    key: &str,
    closed: &mut Option<Element>,
) -> Result<Stop> {
    if stopped(handle, &why) {
        *closed = settle(inner, handle, turn, Stop::User, baseline)?;
        return Ok(Stop::User);
    }
    let text = Text::error(key).args(serde_json::json!({"why": format!("{why:#}")}));
    inner.emit(handle.id, Element::Notice(Notice { text }));
    if let Ok(event) = settle(inner, handle, turn, Stop::Broken, baseline) {
        *closed = event;
    }
    Err(why)
}

// Take both boxes into the running turn at a blocking point: wakes first, then the slot. Every text taken is already a block row; `true` = something was taken, so the turn goes on.
fn take_mail(
    inner: &Arc<Inner>,
    handle: &Handle,
    turn: i64,
    transcript: &super::super::session::history::Transcript,
) -> Result<bool> {
    let mut taken = false;
    while let Some(text) = handle.mailbox.take_wake() {
        let (block_id, msg) = pen::turn::append(
            &inner.writer,
            turn,
            BlockKind::Wake,
            None,
            text.clone(),
            None,
        )?;
        inner.emit(handle.id, Element::Stream(Stream::Wake(text)));
        transcript.append_user(turn, block_id, msg);
        taken = true;
    }
    // A letter joins the turn it landed in: the writer echoes it, the watchers read the text.
    if let Some(letter) = handle.mailbox.take() {
        let (block_id, msg) = pen::turn::append(
            &inner.writer,
            turn,
            BlockKind::User,
            letter.prefix.clone(),
            letter.text.clone(),
            letter.suffix.clone(),
        )?;
        inner.emit(
            handle.id,
            Element::Mailbox {
                turn,
                text: Some(letter.text),
                prefix: letter.prefix,
                suffix: letter.suffix,
            },
        );
        transcript.append_user(turn, block_id, msg);
        taken = true;
    }
    Ok(taken)
}
