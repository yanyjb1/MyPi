# session

One conversation on the wire: a connection any number of readers may share, and the structural window that goes with it.

## 1. Design / Schema

### The unit

`Session` is one conversation. It speaks `ipc::contract::Frame` in both directions and decodes nothing: `kind`, `name` and `payload` cross unchanged.

### The identity

`open(endpoint, id)` starts bound or unbound. `attach(id)` binds the conversation, `detach()` releases it. While bound, every frame on its way out carries the `session` field, filled in when the writer left it out; while unbound, frames leave exactly as they were written, which is what a draft's opening frame needs.

### Entry points

`open`, `attach`, `detach`, `send`, `next`, `structure`, `close`, `hang_up`.

`send` writes one frame, says nothing about any answer, and returns whether the write reached the wire. `next` blocks until the server says something and hands that one frame back, folding it into the window on the way; it returns `None` once the connection is gone. `close` sends the sign-off; `hang_up` shuts the socket, which wakes a reader asleep in `next`.

### Shared readers

One `Session` is shared by more than one reader at once: a terminal loop sleeping on it, or a bridge holding several conversations each on its own. The identity and the window sit behind a lock, so any number of readers may share one `Session`; a write waits for no answer, so only `next` blocks.

### The window

`Structure` holds the rounds: turn id, closed block ranges, and whether the round is a compaction. It is keyed by turn id, so key order is round order and the newest round comes last.

Three shapes reach it:

1. carrying `structure` (a `call init` answer) replaces the window.
2. carrying `turn` and `ranges` (a structure receipt, closed or not) sets that round.
3. carrying `signal: rewind` and `block` drops everything after that block, keeping the round that owns it only to its head.

`attach` and `detach` empty the window: a round belongs to one conversation. A frame naming another session changes nothing. `structure()` hands back a copy: a reference a reader keeps, not state it drives.

## 2. Design intent

- **The postman does not open the mail.** What a front end draws is decoded by whoever draws it.
- **One record of how far the conversation reaches.** A front end may keep its own copy for whatever it re-lays; this one is the authority on rounds.
- **A cut is a block, not a round.** A rewind names the block the user kept, and the server does not decide which round survives.
- **One session, many readers.** The terminal and the bridge stand on the same single-conversation ground; neither reaches past it to the connection.

## 3. Unresolved

1. No reconnect: a dead connection ends `next`, and each reader decides what to tell its own upstream.
2. Every `open` is its own front end, named so no two connections share one name.

## 4. Config fields

None.
