# history — the transcript the reader scrolls

This zone draws the conversation: the positions the reader walks, the rows each position takes, and the window on screen. The session owns the conversation itself; this zone holds only what it asked for, and it reaches the server only through the asks it posts into the shared box.

## 1. Design intent

1. **One sequence, one number per position**, so the walk, the laid rows, the focus and every receipt address a position by the same number, and a position can exist long before its content does.
2. **A position keeps its number**, so a rewind, an eviction or a refetch leaves a hole instead of shifting what the reader is looking at.
3. **Content lives in exactly one place**, so one block is one copy: no second table, no cache answering a second time for the same block.
4. **The budget counts positions that hold content**, so memory does not follow the length of the conversation; a block that leaves comes back through the same ask as one that never arrived.
5. **The budget settles against the window the last draw kept**, one overscan wide, so a scroll never takes away a row it is about to draw.
6. **Drawing follows a counter**, so an idle frame costs a comparison and only an animation draws without content.

## 2. Deliberately not done / known limits

1. The structural snapshot is the only account of the conversation's shape; block content arrives through a per-round ask.
2. A truncated result's full text lives in the artifact store and no front end can read it; a stored block carries only the last line of the result text.
3. A writer's card previews the text that landed but has no old file to diff against.
4. A dropped block's position keeps drawing a placeholder until an ask brings its content back; a rewind or a retracted line leaves a hole no ask fills.