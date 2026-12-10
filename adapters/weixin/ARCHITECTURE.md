# adapters/weixin — architecture

## Roles

1. The dispatcher holds the whole bot — the paired contact, the hosted sessions, and the one talked-to session — and hands each inbound message to the right handler.
2. A live stream belongs to one talked-to session; it folds the pieces the door sends into a turn and sends a block as one message once that block ends.
3. The outbox is one ordered queue on one thread, so messages leave in the order produced and a refused send is retried.
4. The door is the bridge client: one call and its answer, and one connection's stream of frames.
5. The Weixin client is the iLink backend and nothing else: the long poll, text out, the typing ticket, and encrypted media both ways.

## Flow

1. Inbound: the dispatcher records the context token, pairs the first contact, ignores anyone else, and hands the words and any attachment to the handler.
2. Stream: the talked-to session's live stream keeps it booked on the server; a block leaves as one message at a boundary, a new call, or once it stops growing.
3. Hand-over: the dispatcher gives a session to the door, drops its live stream, and polls the door's host list; the first round that ends under a hand-over is said once.
4. Login: with no token the dispatcher draws a code, polls its status, and writes what the backend returns.
5. Persistence: only the token, pairing, backend address and context tokens survive a restart; hosted sessions and the draft die with the process.

## Boundaries

1. The bot is always a client of the door, never the server or a session's internals.
2. The Weixin client never learns of sessions; the dispatcher never speaks the raw backend.
3. A session has no file field, so files cross only as paths named to the model.
4. The kinds of inbound items, the frame names of the door's stream, and the remembered keys must move together with their producers.
