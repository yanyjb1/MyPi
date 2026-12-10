# request — architecture

## Dependency boundaries

1. This half may not open a database, read a configuration file, name a tool, or touch a session row; every value it needs is handed in.
2. Storage is the loop's business alone: this half reads history through the port it is handed and writes blocks through the sink it is handed.
3. A protocol knows its host's dialect and nothing above it; no protocol is told what a model accepts, because that is the model entry's declaration.
4. A tool's definition reaches this half as an opaque value; the tool layer owns its shape.

## Internal roles

1. The action layer answers the loop's three requests — one lap, one results batch, one compaction — and routes each piece and block to the write end.
2. The builder turns stored messages into wire messages and assembles one request's body: the system prompt, the history, the tool manuals and the thinking effort.
3. The protocol serializes one body into bytes and decodes one stream back into pieces, closed blocks and calls; it alone decides what a call is worth.
4. The transport owns one session's reusable connection: it sends bytes, waits on a cancellable read, and decides when a failure is worth another attempt.
5. The write end forwards pieces to the live line and lands blocks one behind, so the last block can carry the bill and a resent lap starts clean.

## Flow of control

1. A lap asks the history for the session's messages, assembles a body, serializes it once and hands the same bytes to the connection on every attempt; the decoder then writes pieces and closed blocks into the write end, which forwards pieces as they arrive and lands blocks as they close.
2. A stop belongs to the session's connection rather than to the retry loop, which lets a blocked read end at once and a fresh connection take its place before the next request.
3. A reply that ran to its end keeps only calls whose arguments arrived whole, and one torn mid-arguments on its own leaves no call and is resent; a reply the user stopped reaches the call gate as interrupted, and the calls it had begun are salvaged into whole argument objects and returned, so the tool layer receives calls rather than nothing.
4. A results batch resolves citations, writes each artifact, and lands one block per result; a result naming no call, or a call without a result, fails the batch.
5. A compaction plans its cut, streams the summary, checks that the summary is smaller than the region it replaces, and writes nothing when it is not.

## Must stay in step

1. The block kinds and every protocol's decode: a new kind needs every dialect to produce it and the write end to carry it.
2. The call gate and the retry loop: a call torn on its own and a reply that delivered neither text nor one whole call are the retryable failures, because a stopped reply's calls are kept rather than resent.
3. The effort ladder and the model entry: a rung a model does not declare may never be set, and the effort never enters the stored history.
4. The citation scheme and retrieval: the same content keeps its citation across sessions and restarts.
