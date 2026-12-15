# local — the numbered sequence and its content

## Responsibility boundary

This region holds the one numbered sequence of positions and the content sitting on them, the regions that order that content, and the on-demand fetching of blocks the screen still lacks. It does not lay rows, build products, decide what to draw, or speak to the socket.

## Design intent

1. One number per position, so the walk, the focus, the receipts and the laid rows all address a position by the same number.
2. A position keeps its number through a rewind, an eviction or a refetch, leaving a hole instead of shifting what the reader is looking at.
3. Content is held once per block, and admission stamps decide that the oldest content leaves the budget first.
4. A position can exist long before its content does: a running entry or a not-yet-fetched block draws a placeholder, not a hole in the numbering.
5. Fetching is on demand, one round at a time plus the anchor's neighbours, and only for positions past the prefetch layer's reach that hold no content.

## Deliberately not done / known limits

1. The sequence keeps and drops a position's product but never builds it; building belongs to the product layer.
2. It does not decide the eviction size or the window; it only evicts by the budget it is handed and reports what left.
3. A retracted line leaves a hole no ask fills, and a dropped block keeps its placeholder until a fetch brings its content back.
