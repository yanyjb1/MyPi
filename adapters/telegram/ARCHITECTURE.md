# adapters/telegram — architecture

## Roles

1. The dispatcher holds the whole bot — the paired account, the hosted sessions, and the one talked-to session — and hands each inbound message to the right handler.
2. A live stream belongs to one talked-to session; it folds the pieces the door sends into a turn and sends a block as one message once that block ends.
3. The outbox is one ordered queue on one thread, so messages leave in the order produced and a refused send is retried.
4. The door is the bridge client: one call and its answer, and one connection's stream of frames.
5. The Telegram client is the Bot API and nothing else: the poll, text, files, and large bodies cut into messages.

## Flow

1. Inbound: the dispatcher pairs the first account, ignores anyone else, and turns text into a prompt to the talked-to session or the draft.
2. Stream: the talked-to session's live stream is what keeps it booked on the server; a block leaves as one message when a boundary, a new call, or the round's receipt ends it.
3. Hand-over: the dispatcher gives a session to the door, drops its live stream, and polls the door's host list; the first round that ends under that hand-over is said once, later rounds are silence.
4. Reconnect: an ended stream is asked for again, and the round resumes from its first frame so already-said pieces are skipped.
5. Persistence: only the token and the paired account survive a restart; hosted sessions and the draft are the process's own and die with it.

## Boundaries

1. The bot is always a client of the door, never the server or a session's internals.
2. The Telegram client never learns of sessions; the dispatcher never speaks the raw API.
3. A session has no file field, so files cross only as paths named to the model.
