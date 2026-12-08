# request architecture

## Files

- `request.rs` — module declarations and re-exports; no logic
- `ask.rs` — `Request`: the three actions, the options it is built with, the forwarder that routes pieces and blocks
- `contract.rs` — every shape the loop fills or reads: `Ask`, `LapInput`, `LapReply`, `ResultsInput`, `CompactInput`, `CompactReply`, `Borrow`, `Stop`, `Retention`, `Transport`, `ToolCall`, `ToolResult`, `Spill`, `Block`, `Kind`, `Effort`, `Artifact`, `BlockSink`, `History`, `TurnView`, `Piece`, `Reference`
- `live.rs` — the live line: `Event`, `Stream`, `Notice`, `ToolEvent`, `Line`
- `message.rs` — the stored `Message`, the wire `WireMessage`, `WireCall`, `ToolDef`, `Usage`, `AssistantMessage`, and the two fixed reply texts
- `transcript.rs` — stored messages to wire messages: the only translation
- `assembly.rs` — one request's body: system prompt, history, tool manuals, thinking effort
- `compact.rs` — the cut, the shrink check, the instruction rendering
- `artifact.rs` — citations, the artifact file, the citation line
- `retry.rs` — policy, failure classes, the notice one failure produces
- `protocol/mod.rs` — module declarations and re-exports only; no logic
- `protocol/contract.rs` — the protocol boundary: `Protocol` (request, decode), `Endpoint`, `ProtocolRequest`, `WireRequest` (serialized bytes), `Output`, and the per-provider `build`
- `protocol/verdict.rs` — the reply verdicts: silence, broken calls, the fault that ends a lap
- `protocol/blocks.rs` — block constructors
- `protocol/sse/` — `read` (one raw line), `frame` (one `data:` field)
- `protocol/stream.rs` — the stream loop: `data:` frames, and whether the turn was cancelled
- `protocol/stitch.rs` — tool calls stitched out of stream deltas, and the one gate deciding a call arrived whole
- `protocol/openai/` — the OpenAI family: `completion`, `deepseek`, each with its own body and decode
- `protocol/openai/completion/` — the standard completion dialect: the request body, the message mapping, the SSE decode
- `transport/mod.rs` — module declarations and re-exports only; no logic
- `transport/client.rs` — one provider connection: its protocol, retry loop, cancellable wait
- `transport/link.rs` — `Link`: one session's reusable connection to its model host, the head timeout and the body's silence deadline, and the reset that drops a broken connection
- `transport/headers.rs` — `Session` and `Round`: the reserved words one session keeps and the ones one round keeps, and the merge that turns a provider's `custom_headers` into one attempt's lines
- `transport/send.rs` — one request on the session's connection: the serialized bytes in, the body as a line reader out, a status error as an `Http` failure

## Relations

- `ask::Request::lap` asks `History::messages`, builds with `assembly::build`, and hands the call to `Client::complete`.
- `Client::complete` serializes its `WireRequest` once, then sends those bytes through `transport::send` on every attempt, and decodes the reader through the same `Protocol`. It owns retry and the notices one failure produces; a torn tool call is resent at once (up to three times), each resend resetting the output's half-written pieces and dropping the connection first, and only a lap still torn after that returns the failure that lands the `SYSTEM:` fault. The stop belongs to the session's `Link`, not to this loop.
- A decoder writes pieces and closed blocks into `Output`; `Forward` forwards pieces to the live line and lands blocks through `BlockSink`, one behind, so the last one can carry the usage. An `Output` also drops its unlanded pieces on `reset`, so a resent lap starts clean.
- `ask::Request::results` resolves citations through `History::holder`, writes each artifact, and lands one block per result.
- `ask::Request::compact` plans the cut with `compact::plan`, builds with `assembly::compaction`, streams the summary, and checks the shrink before returning.
- `transport::send` sends the serialized body on the session's `Link`, which reuses one connection across laps. It never retries; the head may wait the retry timeout, the body may sit silent the protocol's silence deadline. Before the bytes go out it asks the round for this attempt's lines, which merges the built-in and protocol lines with the provider's `custom_headers` and mints whatever reserved word they hold.
- A session's `Handle` owns the header `Session`, so a `session` or `compact` word belongs to that session and no other: the switch to a new model renews it, and so does every landed compaction. A `Round` lives as long as one lap or one compaction, which is what keeps a `request` word still across that round's retries and an `onetime` word fresh on each.
- No protocol says what a model takes: `vision` and the effort rungs are the model entry's own declaration, read by the api and the tools before a write or a read is allowed through. A rung other than `auto` goes out as `reasoning_effort` on both hosts.
- A lap, a results batch and a compaction hand their request body, their wire bytes and their tool outputs back the moment they are done, so nothing of a long session waits for a later, unrelated trim.
- The request half opens no database, reads no configuration file, and never names a tool.

## Callers

- The loop calls the three actions and implements `History` and `BlockSink`.
- The configuration supplies `Options`: the provider table, the retry policy, the output caps, the streaming granularity, and the default retention.
- The loop owns each session's `Link` on its handle: `LapInput` / `CompactInput` carry it, and `Handle::interrupt` raises the session's `Stop`, which shuts the open socket and ends a blocked read at once.
- Storage is reached by the loop, never from here.
