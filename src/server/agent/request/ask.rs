// The three actions the loop asks for: one lap, one batch of results, one compaction.

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};

use super::artifact;
use super::assembly;
use super::compact;
use super::contract::{
    Ask, CallContext, CompactInput, CompactReply, LapInput, LapReply, ResultsInput,
};
use super::protocol::{Output, blocks};
use super::retry::RetryPolicy;
use super::transport::client::Client;
use crate::server::agent::contract::live::{Line, Stream};
use crate::server::agent::contract::message::{AssistantMessage, Message, Usage};
use crate::server::agent::contract::types::{
    Artifact, Block, BlockSink, Kind, Reference, Retention, Stop, ToolCall,
};
use crate::server::config::Provider;

// How much of the stream a front end sees as it arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Streaming {
    // One piece per chunk.
    Immediate,
    // One piece per block.
    Buffered,
}

// Everything the request half is configured with at startup.
pub struct Options {
    pub providers: Vec<Provider>,
    pub retry: RetryPolicy,
    // Per `provider:model` caps, from the model table; every address must have one.
    pub output_caps: std::collections::BTreeMap<String, u32>,
    pub streaming: Streaming,
    // Characters a compaction keeps when the caller names no budget.
    pub retain_tail: usize,
}

impl Options {
    // The cap one address runs with; the model table declares one per address, so a missing one is a
    // session naming a model that file no longer carries.
    fn cap(&self, transport: &crate::server::agent::contract::types::Transport) -> Result<u32> {
        let address = format!("{}:{}", transport.provider, transport.model);
        self.output_caps
            .get(&address)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("models.yml carries no maxOutputTokens for {address}"))
    }
}

// The request half.
pub struct Request {
    options: Options,
    // One client per address; two sessions on two models never evict each other.
    clients: Mutex<
        std::collections::BTreeMap<crate::server::agent::contract::types::Transport, Arc<Client>>,
    >,
}

impl Request {
    pub fn new(options: Options) -> Result<Self> {
        if options.output_caps.is_empty() {
            bail!("the model table declares no output cap");
        }
        Ok(Self {
            options,
            clients: Mutex::new(std::collections::BTreeMap::new()),
        })
    }

    // The client for one address, built the first time that address is asked for.
    fn client(
        &self,
        transport: &crate::server::agent::contract::types::Transport,
    ) -> Result<Arc<Client>> {
        let mut clients = self.clients.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(client) = clients.get(transport) {
            return Ok(client.clone());
        }
        let provider = self
            .options
            .providers
            .iter()
            .find(|provider| provider.name == transport.provider)
            .with_context(|| format!("no provider named {}", transport.provider))?;
        let client = Arc::new(Client::new(provider, &transport.model, self.options.retry));
        clients.insert(transport.clone(), client.clone());
        Ok(client)
    }

    fn send(
        &self,
        ctx: &CallContext,
        messages: &[Message],
        tail: Option<&str>,
        sink: Option<&dyn BlockSink>,
    ) -> Result<AssistantMessage> {
        let client = self.client(&ctx.transport)?;
        let req = assembly::build(
            client.model(),
            self.options.cap(&ctx.transport)?,
            true,
            &ctx.system,
            messages,
            tail,
            ctx.tools_json.as_ref(),
            ctx.effort,
            ctx.sampling,
        );
        let line = Line::new(ctx.live.clone(), ctx.session);
        let mut forward = Forward::new(&line, sink, self.options.streaming);
        let mut round = super::transport::headers::Round::new(&ctx.headers);
        let outcome = client.complete(req, &mut forward, &line, &ctx.stop, &ctx.link, &mut round);
        match outcome {
            Ok(message) => {
                let usage = (sink.is_some() && !message.interrupted).then_some(message.usage);
                forward.finish(usage)?;
                Ok(message)
            }
            Err(e) => {
                forward.abandon();
                Err(e)
            }
        }
    }
}

impl Ask for Request {
    fn lap(&self, input: LapInput) -> Result<LapReply> {
        let stored = input.ctx.history.messages(input.ctx.session)?;
        let message = self.send(&input.ctx, &stored, None, Some(input.blocks.as_ref()))?;
        Ok(LapReply {
            stop: if message.interrupted {
                Stop::User
            } else {
                Stop::Model
            },
            usage: message.usage,
            calls: message.calls.iter().map(call_of).collect(),
        })
    }

    fn results(&self, input: ResultsInput, blocks: &dyn BlockSink) -> Result<()> {
        let ResultsInput {
            calls,
            results,
            history,
            ..
        } = input;
        for run in &results {
            if !calls.iter().any(|c| c.call_id == run.call_id) {
                bail!("a result names no call: {}", run.call_id);
            }
        }

        let mut known: Vec<Reference> = Vec::new();
        let ts = crate::platform::time::now_stamp();

        for run in results {
            let (text, attached) = match run.spill {
                Some(spill) => {
                    let (hash, reference) =
                        artifact::resolve(&spill.content, &mut known, history.as_ref())?;
                    let mut text = run.result;
                    text.push_str(&artifact::citation(&reference, &spill.content));
                    (
                        text,
                        Some(Artifact {
                            name: spill.name,
                            content: spill.content,
                            hash,
                            reference,
                        }),
                    )
                }
                None => (run.result, None),
            };
            // The cut-short reason is the last line: after the body and its artifact note.
            let text = match run.reason.as_deref() {
                Some(reason) => format!("{text}\n[{reason}]"),
                None => text,
            };
            blocks.land(
                Block {
                    kind: Kind::ToolResult,
                    ts: Some(ts.clone()),
                    call_id: Some(run.call_id.clone()),
                    ok: Some(run.items.clone()),
                    result: Some(text),
                    images: (!run.images.is_empty()).then(|| run.images.clone()),
                    memo: run.memo.clone(),
                    duration_ms: Some(run.duration_ms),
                    ..Block::default()
                },
                attached,
            )?;
        }
        Ok(())
    }

    fn compact(&self, input: CompactInput) -> Result<CompactReply> {
        let (messages, meta) = input.ctx.history.indexed(input.ctx.session)?;
        let retention = input
            .retention
            .unwrap_or(Retention::Chars(self.options.retain_tail));
        let plan = compact::plan(&messages, &meta, retention, input.turn);
        let region = &messages[..plan.cut];
        if region.is_empty() {
            bail!("nothing to compact");
        }
        let message = self.send(&input.ctx, region, Some(&input.instruction), None)?;
        if message.interrupted {
            bail!("the compaction was interrupted; the context is untouched");
        }
        if message.content.trim().is_empty() {
            bail!("the summarizing model returned nothing; the context is untouched");
        }
        compact::check_shrink(&message.content, region)?;

        Ok(CompactReply {
            text: message.content,
            usage: message.usage,
            borrows: plan.borrows,
        })
    }
}

fn call_of(call: &crate::server::agent::contract::message::WireCall) -> ToolCall {
    ToolCall {
        call_id: call.id.clone(),
        name: call.name().to_string(),
        args: call.function.arguments.clone(),
        intent: call.intent(),
    }
}

// The write side of one request: pieces go out now; when a sink is attached, blocks are held one behind so the last one can carry the bill.
struct Forward<'a> {
    line: &'a Line,
    sink: Option<&'a dyn BlockSink>,
    streaming: Streaming,
    buffered: Vec<Stream>,
    pending: Option<Block>,
    // Streamed text no block has claimed yet: it lands if the lap dies.
    text: String,
    // Streamed thinking no block has claimed yet.
    thinking: String,
    ts: Option<String>,
    failure: Option<anyhow::Error>,
}

impl<'a> Forward<'a> {
    fn new(line: &'a Line, sink: Option<&'a dyn BlockSink>, streaming: Streaming) -> Self {
        let ts = sink.map(|_| crate::platform::time::now_stamp());
        Self {
            line,
            sink,
            streaming,
            buffered: Vec::new(),
            pending: None,
            text: String::new(),
            thinking: String::new(),
            ts,
            failure: None,
        }
    }

    fn flush(&mut self) {
        for piece in coalesce(std::mem::take(&mut self.buffered)) {
            self.line.stream(piece);
        }
    }

    // The bill rides an increment of the kind the block it was written on carries.
    fn bill(&self, block: &Block, usage: Usage) {
        let piece = match block.kind {
            Kind::Assistant => Stream::Text {
                text: String::new(),
                usage: Some(usage),
            },
            Kind::Reasoning => Stream::Thinking {
                text: String::new(),
                usage: Some(usage),
            },
            _ => Stream::Arguments {
                call_id: block.call_id.clone().unwrap_or_default(),
                name: String::new(),
                text: String::new(),
                usage: Some(usage),
            },
        };
        self.line.stream(piece);
    }

    fn land(&mut self, mut block: Block) -> Result<()> {
        let Some(sink) = self.sink else {
            return Ok(());
        };
        block.ts = self.ts.clone();
        sink.land(block, None)
    }

    // Land the held block; the bill rides it when there is one.
    fn land_pending(&mut self, usage: Option<Usage>) {
        let Some(mut block) = self.pending.take() else {
            return;
        };
        if let Some(usage) = usage {
            block.usage = Some(usage);
            self.bill(&block, usage);
        }
        if let Err(e) = self.land(block)
            && self.failure.is_none()
        {
            self.failure = Some(e);
        }
    }

    // Close the lap: the held block takes the bill (never on an interrupt) and lands. A write that failed mid-lap surfaces here.
    fn finish(&mut self, usage: Option<Usage>) -> Result<()> {
        self.flush();
        self.land_pending(usage);
        match self.failure.take() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    // The lap died: land the held block and the pieces already shown, without a bill.
    fn abandon(&mut self) {
        if self.sink.is_none() {
            return;
        }
        self.land_pending(None);
        for (kind, content) in [
            (Kind::Reasoning, std::mem::take(&mut self.thinking)),
            (Kind::Assistant, std::mem::take(&mut self.text)),
        ] {
            if !content.is_empty() {
                let _ = self.land(blocks::text(kind, &content));
            }
        }
    }
}

impl Output for Forward<'_> {
    fn stream(&mut self, piece: Stream) {
        if self.sink.is_some() {
            match &piece {
                Stream::Text { text, .. } => self.text.push_str(text),
                Stream::Thinking { text, .. } => self.thinking.push_str(text),
                _ => {}
            }
        }
        match self.streaming {
            Streaming::Immediate => self.line.stream(piece),
            Streaming::Buffered => self.buffered.push(piece),
        }
    }

    fn block(&mut self, block: Block) {
        self.flush();
        self.line.stream(Stream::Boundary);
        if self.sink.is_none() {
            return;
        }
        match block.kind {
            Kind::Assistant => self.text.clear(),
            Kind::Reasoning => self.thinking.clear(),
            _ => {}
        }
        if self.failure.is_some() {
            return;
        }
        if let Some(previous) = self.pending.replace(block)
            && let Err(e) = self.land(previous)
        {
            self.failure = Some(e);
        }
    }

    fn reset(&mut self) {
        self.buffered.clear();
        self.pending = None;
        self.text.clear();
        self.thinking.clear();
        self.failure = None;
    }
}

fn append_piece(held: &mut String, usage: &mut Option<Usage>, more: &str, bill: Option<Usage>) {
    held.push_str(more);
    if bill.is_some() {
        *usage = bill;
    }
}

// Merge adjacent pieces of the same kind: one block, one piece.
fn coalesce(pieces: Vec<Stream>) -> Vec<Stream> {
    let mut out: Vec<Stream> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        match (out.last_mut(), piece) {
            (
                Some(Stream::Text { text: held, usage }),
                Stream::Text {
                    text: more,
                    usage: bill,
                },
            )
            | (
                Some(Stream::Thinking { text: held, usage }),
                Stream::Thinking {
                    text: more,
                    usage: bill,
                },
            ) => append_piece(held, usage, &more, bill),
            (
                Some(Stream::Arguments {
                    call_id: held_id,
                    name: held_name,
                    text: held,
                    usage,
                }),
                Stream::Arguments {
                    call_id,
                    name,
                    text: more,
                    usage: bill,
                },
            ) if *held_id == call_id => {
                if held_name.is_empty() {
                    *held_name = name;
                }
                append_piece(held, usage, &more, bill);
            }
            (_, piece) => out.push(piece),
        }
    }
    out
}
