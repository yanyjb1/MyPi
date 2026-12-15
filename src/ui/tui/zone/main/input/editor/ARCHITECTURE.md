# editor — architecture

## Dependencies

1. Allowed: the shared text-wrapping type used for vertical motion, the width and glyph helpers, and standard time and collections.
2. Forbidden: it must not know the input host, key meanings, commands, the statusline, the wider page, or any rendering; callers reach it only through the editor and history it exports.

## Internal roles

1. The buffer holds the characters, the cursor index and the undo stack, and is the only role that produces or consumes text; every edit and motion is one buffer operation that reports whether the row changed.
2. The undo stack records snapshots around edits, coalescing runs of typing and otherwise keeping one step per edit, and restores a snapshot on undo or forward on redo.
3. The paste store keeps collapsed paste bodies keyed by an id, writes a marker into the buffer, expands markers into fenced content on submit, and reports marker spans so an edit treats a marker as one unit.
4. The separator policy classifies characters so word motion and word deletion stop at hard boundaries or script changes.
5. The history ring holds recently submitted lines and a browsing position, so up and down recall older lines and a fresh edit ends browsing.

## Control flow

1. One intent becomes one buffer operation: the buffer checkpoints a snapshot, mutates the characters or the cursor, and reports whether anything changed.
2. Vertical motion is resolved against the wrapped text with a carried goal column, so repeated moves keep the visual column.
3. What leaves the buffer is the expanded text with markers resolved; the host records the submitted line in history, and a fresh edit ends browsing.
