# history — architecture

## Dependency boundaries

1. This zone draws and lays; it does not fetch a session's structure, decide what a turn is, or read the database. Everything it needs arrives as a frame, a config value or a fetched row.
2. It asks the session for the structure, the blocks of a range, the config and the bill, and it posts every ask itself into the shared box; it never speaks to the socket.
3. It may not know the app, the server or the agent loop. Its only contract upward is the zone contract: claims, shouts, the shared handles and the structure it is handed.
4. It may read the theme, the display width helpers and the action vocabulary, because those are the front end's common ground; anything a single tool's card needs is that card's own business.

## Internal roles

1. **The local section** is the one holder of positions. Each position is a numbered place in the finished conversation or an entry of the round still running, and it carries its content and its product; the running region hands its blocks over to the finished one as receipts arrive.
2. **The prefetch layer** lays segments in render order and holds them, with the gaps between them; it evicts by segment, whole segments only.
3. **The product layer** turns one block into rows at a width. It is built on first use, kept on the block, and dropped when its content, the width or the fold budget moves.
4. **The frame** is the only thing that decides to draw: it compares the zone's revision with the one the last draw showed, and an idle front end runs no layout at all.
5. **The wire** decodes one frame and never lays: a piece grows a running entry, a block binds to the slot its id owns, and a structure receipt hands over the numbers of the rows this front end does not hold yet.

## Flow

1. A structure receipt arrives first, so every id has its place before any content does; the ids this front end already holds are not the receipt's own.
2. A receipt that does not line up with the running region is taken as the truth: its positions are reserved, its rows fetched, and each row bound to its own position as it arrives. Nothing grows beside it until the last one is in hand.
3. A piece appends to a running entry and marks that position; a text piece instead grows the product in place and records the tail the run must lay again.
4. A draw settles both sets once: a dirty position loses its rows and product, a grown one loses only its tail, the budget is settled against the window the last draw kept, and blocks the draw lacked leave as one ask.
5. A user line that arrives while a refetch is owed is held back until that wipe is done, because the wipe would take it with it.

## Must stay in step

1. A block kind and its product, and a segment kind and the way its rows are laid: a new kind needs both.
2. The config keys this zone asks for and the two places that read them: those two decide what a key reaches, not the server.
3. A tool's memo shape and its card renderer: the card draws what the memo carries, or the result text when the tool hands back no memo.
4. Whatever moves the screen and the budget that stocks the side it moved toward: a move away from the newest place must land on a place, or the screen stops answering.
5. An ingest path and the mark it sets, or the tail it records for a text piece: whatever changes a position's content must mark it, or the screen keeps the rows it drew before.
