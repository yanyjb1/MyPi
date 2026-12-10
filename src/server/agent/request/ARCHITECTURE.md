# request — architecture

## Dependency boundaries

1. This half may not open a database, read a configuration file, name a tool, or touch a session row; every value it needs is handed in.
2. Storage is the loop's business alone. This half reads history through the port it is handed and writes blocks through the sink it is handed.
3. A protocol knows its host's dialect and nothing above it: no protocol is told what a model accepts, because that is the model entry's declaration.
4. A tool's definition reaches this half as an opaque value; the tool layer owns its shape.

## Internal roles

1. **The action layer** answers three requests from the loop — one lap, one results batch, one compaction — and routes each piece and block to the write end.
2. **The translator** turns stored messages into wire messages, and it is the only place that does.
3. **The assembler** builds one request's body: the system prompt, the history, the tool manuals and the thinking effort.
4. **The protocol** serializes one body into bytes and decodes one stream back into pieces, closed blocks and calls. It decides what a call is worth, and the same gate covers both a reply that ran to its end and a reply the user stopped.
5. **The transport** owns one session's reusable connection: it sends bytes, waits on a cancellable read, and decides when a failure is worth another attempt.
6. **The write end** forwards pieces to the live line and lands blocks one behind, so the last block can carry the bill and a resent lap starts clean.

## Flow of control

1. A lap asks the history for the session's messages, assembles a body, serializes it once, and hands the bytes to the connection on every attempt.
2. A stop belongs to the session's connection rather than to the retry loop, which is what lets a blocked read end at once and a fresh connection take its place before the next request.
3. A decoder writes pieces and closed blocks into the write end; the write end forwards pieces as they arrive and lands blocks as they close.
4. A reply the user stopped reaches the call gate as interrupted: the calls it had begun are salvaged into whole argument objects and returned, so the tool layer receives calls rather than nothing.
5. A results batch resolves citations, writes each artifact, and lands one block per result; a result naming no call, or a call without a result, fails the batch.
6. A compaction plans its cut, streams the summary, checks that the summary is smaller than the region it replaces, and writes nothing when it is not.

## Must stay in step

1. The block kinds and every protocol's decode: a new kind needs every dialect to produce it and the write end to carry it.
2. The call gate and the retry loop: only a call torn on its own is a retryable failure, because a stopped reply's calls are kept rather than resent.
3. The effort ladder and the model entry: a rung a model does not declare may never be set, and the effort never enters the stored history.
4. The citation scheme and retrieval: the same content keeps its citation across sessions and restarts.
