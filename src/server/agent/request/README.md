# request

The request half talks to one model host: it turns a session's stored history into one outbound call, decodes the reply as it streams, cuts it into blocks and hands each block to the loop's write end. It also turns a batch of tool results into result blocks, and it runs compaction. It does not open turns, run tools or touch session state.

## 1. Design intent

1. **Bytes cross the pipe, not trees.** A protocol serializes its own dialect straight into one byte buffer, so no whole-history tree is ever built; those bytes are reused across retries and a child process forwards them untouched.
2. **The host owns the wire, the domain owns the block.** The block kinds are decided here once, so the loop and storage never learn a wire format.
3. **The loop reads a session once.** The history port hands out one shared snapshot per session, so a lap never copies it.
4. **Increments and blocks are two different things.** Pieces reach the live line as they arrive; a block is written once, when it closes, which is why the last block is held back far enough to carry the bill.
5. **A body is built once and reused untouched.** The body is serialized once and stays unchanged across retries, while the head is assembled at the last moment.

## 2. Deliberate non-goals and known limits

1. An interrupt is a single stop: it closes the session's connection and settles as interrupted, with no notice, no retry and no error text.
2. Compaction sends only what it replaces, so the prefix up to the cut stays byte-identical to the previous real call.
3. A reply with neither text nor one whole call is a failure, never a quiet success: it is resent whole, and when the resends run out the turn closes as broken.
