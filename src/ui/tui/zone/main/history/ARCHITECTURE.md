# history — architecture

## Dependency boundaries

1. This zone draws and lays; it does not fetch a session's structure, decide what a turn is, or read the database. Everything it needs arrives as a frame, a config value or a fetched row.
2. It asks the session for the structure, the blocks of a range, the config and the bill, and it posts every ask itself into the shared box; it never speaks to the socket.
3. It may not know the app, the server or the agent loop. Its only contract upward is the zone contract: claims, shouts, the shared handles and the structure it is handed.
4. It may read the theme, the display width helpers and the action vocabulary, because those are the front end's common ground; anything a single tool's card needs is that card's own business.

## Internal roles

1. **The section** is the one holder of the sequence: one number per position, and what sits on it — a block, with its upstream id once there is one, its content and its laid form; a line this front end says; or nothing at all.
2. **The prefetch layer** lays segments over the sequence in render order and holds them whole, with the gaps between them; it evicts by segment, whole segments only.
3. **The product layer** turns one block into segments or rows at a width; it is built on first use, kept on the position, and dropped when the content, the width or the fold budget moves.
4. **The frame** is the only thing that decides to draw: it compares the zone's revision with the one the last draw showed, and an idle front end runs no layout at all.
5. **The wire** decodes one frame and never lays: a piece grows the open position at the newest end, a fetched row binds to the position its id already owns, and a receipt settles the numbering.

## Flow

1. Entries still running carry no id and sit in the same sequence as everything else, at the newest end; a receipt whose ids line up hands each of them its id where it stands, so no second table is needed.
2. A receipt that does not line up is taken as the truth: the running entries keep their numbers as holes, the receipt's ids take fresh numbers in range order, their rows are fetched and bound as they arrive, and nothing grows beside the round until its last row is in hand.
3. A draw settles both change sets once: a dirty position loses its rows and product, a grown one loses only its tail, the budget is settled against the window the last draw kept, and blocks the draw lacked leave as one ask.
4. Content past the budget goes while its position stays, and the next move toward it asks for it again; an exchange is kept or dropped whole, because a card draws both halves.
5. A line this front end says takes a position of its own and never goes upstream; a short one dies when the next lasting content lands.

## Must stay in step

1. A block kind and its product, and a segment kind and the way its rows are laid: a new kind needs both.
2. The config keys this zone asks for and the two places that read them: those two decide what a key reaches, not the server.
3. A tool's memo shape and its card renderer: the card draws what the memo carries, or the result text when the tool hands back no memo.
4. Whatever moves the screen and the budget that stocks the side it moved toward: a move away from the newest place must land on a place, or the screen stops answering.
5. Whatever changes a position's content must mark it, and nothing may renumber a position in place: a stale mark or a shifted number draws the wrong rows.