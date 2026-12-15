# statusline — architecture

## Dependencies

1. Allowed: the followed row's snapshot (the input context), the accent and fixed color helpers, the workspace status scanner, the text width and glyph helpers, and standard time.
2. Forbidden: it must not touch the draft text, key meanings, commands, the outgoing queue, or any part of the page apart from the snapshot it reads; it produces only laid-out row spans.

## Internal roles

1. The decoration set defines each entry, its side and priority, renders it from the snapshot, and carries the only timing state: the animation step and the workspace scan.
2. The layout orders entries by side and rank, assembles them into one row, drops the weakest until it fits the width, and fits flexible decorations into the remaining budget.
3. The theme maps the live accent to the color slots each decoration paints with, giving one snapshot per frame.

## Control flow

1. A tick advances the animation and, on its interval, refreshes the scanned workspace state, reporting whether the row changed.
2. Render takes the current snapshot, lets the decoration set produce spans, and lets the layout drop and fit them to the available width.
3. Selection is by rank, not position: when the row must shrink, the lowest-ranked decorations go first regardless of side.
