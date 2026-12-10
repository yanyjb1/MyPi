# resume — the session picker

This zone is one full-screen page over the sessions the store holds, narrowed to the current directory until the reader widens it to the whole machine, so a reader can browse, filter, attach to one, or delete one. It only presents what the store answers and decides the meaning of its own keys; it does not know about other zones, the live session, the socket, the database, the agent loop, or the terminal.

## Design intent

1. Refetch on entry: the list is a fact about the outside, so a previous snapshot is never trusted to still hold.
2. The filter is a projection over a fixed order: matching narrows what is visible but never reorders or rewrites the rows.
3. A delete is armed, then confirmed: one keypress can never destroy a session, and both the armed marker and any refusal appear on the very block that was acted on.
4. Every page shares one chassis: the frame, its headings, the filter box and the key hints come from the common page, and this one supplies only its own wording.

## Deliberate limits

1. The memo column is a count, not a list: the picker never asks which memos a session holds.
