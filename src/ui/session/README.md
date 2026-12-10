# session

The front end's shared ground for one conversation: the one connection any number of readers sits on, and the structural window that travels with it.

## 1. Responsibility

This region owns one conversation's wire half — carrying frames out with the conversation's identity filled in, blocking for the next frame in, and folding each inbound frame into a structural window of rounds. It does not decode frames for display, does not render or own any UI state, and does not reconnect a dead transport.

## 2. Design intent

1. The postman does not open the mail: frames cross the session unchanged; whatever a front end draws is decoded by whoever draws it.
2. One authority on rounds: the session is the single record of how far the conversation reaches; a caller may keep its own copy for re-laying, but does not own the truth.
3. One session, many readers: the identity and the window sit behind locks, so a terminal loop and a bridge may share one session; writes never wait, only the blocking read does.
4. A cut is a block, not a round: a rewind names the block the user kept, and the surviving rounds are derived from that block rather than chosen here.

## 3. Deliberately not doing

1. No reconnect: a dead connection ends the blocking read, and each reader decides what to tell its own upstream.
2. One connection follows one conversation: a frame that belongs to another conversation is ignored, never re-routed.
