# product — architecture

## Dependency boundaries

1. Allowed: it reads the block and slot shapes the sequence hands it, the display and syntax helpers, the theme colors, and the shared row and span types; it hands segments and rows upward.
2. Forbidden: it does not number or renumber positions, does not evict, does not fetch or decode frames, does not hold the screen window, and does not speak to the socket or the session. It may grow an open text product in place as pieces arrive, and nothing more.

## Internal roles

1. The product is one block's result — an open text that keeps growing, or fixed rows settled at a width — together with the shape the run consumes.
2. The text product cuts source into segments and grows only its tail as pieces arrive; the fixed product is laid once at a width.
3. A renderer per block kind turns a block into segments or rows, and an exchange resolves both halves first so a card draws the call and its result as one.
4. The tool card family reads a tool's memo into a shared canvas, state and section model, so every card keeps the same shape while its content differs.
5. The todo panel keeps its rows until the list or the width changes.

## Flow

1. A shape resolves a position to what the run gets: segments, fixed rows, rows built on the spot, missing content, or nothing.
2. A compaction phase decides whether a summary is still arriving or done, and only the summary carries the round's banners.
3. When new text lands on an open product, only its tail segment is re-laid from the index the grow reports.
