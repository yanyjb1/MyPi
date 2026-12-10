# session — architecture

## 1. Dependency boundary

1. Upstream is IPC only: one client connection and the frame contract. The session opens the connection, sends frames out, and blocks for the next frame in.
2. The endpoint merely tells the session where the server listens; the session never starts, owns, or reconnects the server.
3. Forbidden: reaching past IPC into transport or server internals, and knowing anything above it — no rendering, no terminal, no zone layout, and no payload beyond the round and the cut.

## 2. Internal roles

1. The connection half carries frames out and blocks for the next one in; it holds no conversation identity and never touches the window.
2. The session owns the conversation identity and the structural window over that single connection.
3. On each inbound frame the session first checks that the frame belongs to the attached conversation, then folds it into the window, then hands the frame back whole.
4. On the way out the session fills in the conversation identity only when the writer left it out, so a caller reading another conversation keeps its own.
5. The window is keyed by round, so key order is round order; binding or releasing a conversation empties it because a round belongs to exactly one conversation.

## 3. Invariants

1. Round boundaries are closed block intervals, oldest round first, matching the structure snapshot the wire delivers.
2. A rewind keeps every round before the one owning the named block, that round trimmed to the named block's head, and nothing after it.
