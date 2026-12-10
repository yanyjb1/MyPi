# request

The request half talks to one model host: it turns a session's stored history into one outbound call, decodes the reply as it streams, cuts it into blocks and hands each block to the loop's write end. It also turns a batch of tool results into result blocks, and it runs compaction. It does not open turns, run tools or touch session state.

## 1. Design intent

1. **Bytes cross the pipe, not trees.** A protocol serializes its own dialect straight into one byte buffer, so no whole-history tree is ever built; the bytes are reused across retries, and a child process forwards them untouched.
2. **The host owns the wire, the domain owns the block.** The block kinds are decided here once, so the loop and storage never learn a wire format.
3. **The loop reads a session once.** The history port hands out one shared snapshot per session, so a lap never copies it.
4. **Increments and blocks are two different things.** Pieces reach the live line as they arrive; a block is written once, when it closes, which is why the last block is held back far enough to carry the bill.
5. **What a model takes, only its own entry says.** Vision and the effort rungs are facts about a model rather than about a wire, so the entry declares them and the doors read the entry.

## 2. A call, and the reply that carries it

1. A call belongs to the turn from the moment the stream began it, and the decoder alone decides what a call is worth.
2. A reply that ran to its end keeps only calls whose arguments arrived whole; a stream cut mid-arguments on its own leaves no call, so the lap is resent rather than half-stored.
3. A reply the user stopped is the other case: it keeps every call it had begun, each one's arguments cut back to the last whole value and closed into one object, so a call the model had started still reaches the tool layer and answers.
4. An interrupt is one stop: it shuts the session's connection and settles as interrupted, with no notice, no retry and no error text.
5. Silence means one thing only, and it is the model's: a reply with neither text nor a call is silence only when the upstream declared a normal ending.

## 3. Boundaries

- This half opens no database, reads no configuration file and never names a tool; the values it needs are handed in at startup.
- Storage is reached by the loop alone. A citation names content rather than a position, so retrieval never depends on which block a text landed in.
- Compaction sends only what it replaces, so the prefix up to the cut stays byte-identical to the previous real call.
- The head is assembled at the last moment, the body is not: a body is serialized once and stays untouched across retries.
