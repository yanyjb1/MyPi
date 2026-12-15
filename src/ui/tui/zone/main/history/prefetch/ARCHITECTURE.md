# prefetch — architecture

## Dependency boundaries

1. Allowed: it reads the sequence only to learn which numbers exist and where a move lands, takes shapes and options from the product layer, and reads the shared row type, the theme accent and the display helpers.
2. Forbidden: it never builds a product or mutates content, never fetches a block, never decodes a frame, and never speaks to the socket or the session.

## Internal roles

1. The run is the contiguous stretch of laid segments around the screen: it holds whole segments with the gap after each, maps a screen position back to a segment and row, and evicts from either end.
2. The draw is the borrowed view of the sequence, the run, the viewport start and the options while rows are laid; it is the only thing that lays and colors.
3. The probe is how a move asks the draw where it would land before committing, so a step never lands on nothing.
4. Coloring turns one segment's source into rows at a width, spans and all, whole so spans survive the line breaks.

## Flow

1. A probe maps a target number or a scroll count to a segment and row; the move is taken only when a place exists, then the run is restarted there.
2. Laying walks the sequence from the viewport start, takes each position's shape, lays a segment whole at the width it has, and stops once the screen is full.
3. The run evicts from the far end as new segments enter the near end, whole segments only, so the window slides without leaving a gap.
