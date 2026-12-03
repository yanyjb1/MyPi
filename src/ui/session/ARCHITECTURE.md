# session — architecture

What is here, what each file holds, who calls whom. Current state only.

## Files

1. `mod.rs` — the module list and the re-exports; public.
2. `up.rs` — `Up`: the connection, frames out, the blocking next, and this front end's name; private.
3. `session.rs` — `Session`: the identity, attach and detach, send, next, the window, close and hang-up; public.
4. `structure.rs` — `Turn`, `Structure`, `ranges_of`: the rounds, their ranges, the snapshot, the cut; public.

## What it talks to

- **`ipc::client`**: one connection; `connect`, `send`, `next`, `close`.
- **`ipc::contract`**: `Frame` only.
- **`ipc::endpoint`**: where the server listens; the session does not start it.
- **Knows nothing about**: terminals, zones, block fields beyond an id, doors' payloads beyond the round and the cut.

## Inside

`Session` holds the identity and the window, each behind a lock, over the one connection. `Up` writes, blocks on the next frame, and names the connection.

`next` takes the next frame off the connection and folds its payload into the window before handing it back whole. `send` fills in the session id and does nothing else.

## Must stay in sync

1. `structure::Turn` and the wire's `ranges` and `compact`: pairwise, closed intervals, oldest round first.
2. The payload shapes the window reads (`structure`, `turn` with `ranges`, `signal: rewind` with `block`) and the api frames that carry them.
3. `Structure::of` and the snapshot a `call init` answer carries.

## Not wired

1. A frame for another conversation is not recognised: one connection follows one conversation.
