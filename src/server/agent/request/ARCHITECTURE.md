# request architecture

## Files

| file | holds |
|---|---|
| `request.rs` | module declarations and re-exports; no logic |
| `ask.rs` | `Request`: the three actions, the options it is built with, the forwarder that routes pieces and blocks |
| `contract.rs` | every shape the loop fills or reads: `Ask`, `LapInput`, `LapReply`, `ResultsInput`, `CompactInput`, `CompactReply`, `Borrow`, `Stop`, `Retention`, `Transport`, `ToolCall`, `ToolResult`, `Spill`, `Block`, `Kind`, `Effort`, `Artifact`, `BlockSink`, `History`, `TurnView`, `Piece`, `Reference`, `ResultsInput` |
| `live.rs` | the live line: `Event`, `Live`, `Stream`, `Notice`, `ToolEvent`, `Line` |
| `message.rs` | the stored `Message`, the wire `WireMessage`, `WireCall`, `ToolDef`, `Usage`, `AssistantMessage`, and the two fixed reply texts |
| `transcript.rs` | stored messages to wire messages: the only translation |
| `assembly.rs` | one request's body: system prompt, history, tool manuals, thinking effort |
| `compact.rs` | the cut, the shrink check, the instruction rendering |
| `artifact.rs` | citations, the artifact file, the citation line |
| `retry.rs` | policy, failure classes, the notice one failure produces |
| `protocol/mod.rs` | module declarations and re-exports only; no logic |
| `protocol/contract.rs` | the protocol boundary: `Protocol` (request, decode), `Endpoint`, `ProtocolRequest`, `WireRequest` (serialized bytes), `Output`, and the per-provider `build` |
| `protocol/verdict.rs` | the reply verdicts: silence, broken calls, the fault that ends a lap |
| `protocol/blocks.rs` | block constructors |
| `protocol/sse/` | `read` (one raw line), `frame` (one `data:` field and the worker's error line) |
| `protocol/stream.rs` | the stream loop: `data:` frames, and whether the turn was cancelled |
| `protocol/stitch.rs` | tool calls stitched out of stream deltas, and the one gate deciding a call arrived whole |
| `protocol/openai/` | the OpenAI family: `completion`, `deepseek`, each with its own body and decode |
| `protocol/openai/completion/` | the standard completion dialect: the request body, the message mapping, the SSE decode |
| `transport/mod.rs` | `Provider`, and sending one call through the session's worker |
| `transport/client.rs` | one provider connection: its protocol, retry loop, cancellable wait |
| `transport/worker.rs` | `SessionWorker` (one child per session, spawned on demand and stopped on demand), the child's framed pipe (a header line, a body length, then the body bytes verbatim), its persistent connection, its greeting deadline, and the stream's silence deadline |

## Relations

- `ask::Request::lap` asks `History::messages`, builds with `assembly::build`, and hands the call to
  `Client::complete`.
- `Client::complete` serializes its `WireRequest` once, then sends those bytes through `transport::send` on every attempt, and decodes the reader through the same `Protocol`. It owns retry and the notices one failure produces; a torn tool call is resent at once (up to three times), each resend resetting the output's half-written pieces first, and only a lap still torn after that returns the failure that lands the `SYSTEM:` fault. The stop belongs to the session's worker, not to this loop.
- A decoder writes pieces and closed blocks into `Output`; `Forward` forwards pieces to the live line and lands blocks through `BlockSink`, one behind, so the last one can carry the usage. An `Output` also drops its unlanded pieces on `reset`, so a resent lap starts clean.
- `ask::Request::results` resolves citations through `History::holder`, writes each artifact, and
  lands one block per result.
- `ask::Request::compact` plans the cut with `compact::plan`, builds with `assembly::compaction`,
  streams the summary, and checks the shrink before returning.
- `transport::send` asks the session's worker for its child and hands over the serialized body, which the child forwards verbatim, and the silence deadline. It never retries.
- No protocol says what a model takes: `vision` and the effort rungs are the model entry's own
  declaration, read by the api and the tools before a write or a read is allowed through. A rung
  other than `auto` goes out as `reasoning_effort` on both hosts.
  front end change one, so a host whose wire has no such field refuses the write instead of
  accepting it silently.
- The request half opens no database, reads no configuration file, and never names a tool.

## Callers

- The loop calls the three actions and implements `History` and `BlockSink`.
- The configuration supplies `Options`: the provider table, the retry policy, the output caps, the
  streaming granularity, and the default retention.
- The loop owns each session's `SessionWorker` on its handle: `LapInput` / `CompactInput` carry it,
  and `Handle::interrupt` is what stops the child's tree.
- Storage is reached by the loop, never from here.
