# history — the transcript the reader scrolls

The zone that draws the conversation: positions, their content, the rows each one takes, and the window on screen. It does not fetch a session's structure, decide what a turn is, or talk to the server except through the asks it posts into the shared box.

## 1. Design intent

1. **Indexes and content are separate**, so a position can exist before its content arrives and the reader can name anything the window holds.
2. **Content lives in exactly two regions**, so one block is one copy: no third table, no cache answering a second time for the same block.
3. **The budget counts content, not positions**, so memory does not follow the length of the conversation; a block that leaves comes back through the same ask as one that never arrived.
4. **The budget settles against the window the last draw kept**, one overscan wide, so a scroll never takes away a row it is about to draw.
5. **Drawing follows a counter**, so an idle frame costs a comparison and only an animation draws without content.

## 2. Roles inside

1. **The local section** holds positions and, per position, its content and its product. A position is a numbered place in the finished conversation or an entry of the round still running; the two regions are what a rewind renumbers and what a receipt hands over.
2. **The prefetch layer** holds laid segments in render order, with the gaps between them; a segment enters whole and leaves whole.
3. **The product** is one block's laid rows, built at the width it will be drawn at and rebuilt when its content, the width or the fold budget moves.
4. **The frame** decides when any of it runs: it holds the revision the last draw showed and hands down nothing while that number has not moved.

## 3. What a receipt means

1. A receipt names the ids a turn kept. The ids this front end does not hold yet are the ones it must ask for, so a receipt naming an earlier lap lines up with a region that lap already emptied.
2. A receipt that does not line up means the running region no longer matches the rows the turn kept. The receipt is then the truth: the zone takes its numbering at once, asks for those rows, and binds each to its own position as it arrives.
3. Until the last row is in hand the running round keeps the screen and the statusline stays busy, so nothing grows beside it; the receipt that closes the round is what ends it.
4. A user line arriving while a refetch is owed is held back, because that refetch wipes the region and would take the line with it; it takes its place once the wipe is done.

## 4. A call and its answer

1. A pair is a call id, never a neighbour, because a round commits every request before any of its results.
2. A card is drawn from both halves of its exchange and rebuilt from the stream it has, so partial arguments already produce a partial card.
3. Every status a card draws comes from the per-item outcomes the result carries, never from the result's text; a call the user interrupted or a deadline cut short is a failure like any other.
4. A card that shows source paints it from the result's memo alone; the backend supplies the coordinates, and a card never works out a syntax of its own.

## 5. Known limits

1. The structural snapshot is read out of the frames this zone declared, and block content arrives through a per-round ask.
2. A truncated result's full text lives in the artifact store and no front end can read it; a stored block carries only the last line of the result text.
3. A writer's card previews the text that landed but has no old file to diff against.
