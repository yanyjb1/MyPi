# prefetch — the laid window around the screen

## Responsibility boundary

This layer lays the sequence's segments into rows at a width in render order and holds one contiguous run of whole segments around the screen, the gaps between them included. It does not own the numbering, the content or the products, it does not fetch, and it does not decode frames.

## Design intent

1. Whole segments only: a segment is laid, colored and evicted as one unit, so a span that crosses a line break survives and nothing is kept half-laid.
2. The run is the only laid thing kept and it stays contiguous around the viewport; anything past its reach is content the screen must ask for again.
3. The viewport start is compared against the last draw, not recomputed, so an idle frame costs a comparison and only a real move re-lays.
4. The gap after a segment belongs to this layer, not to the segment's own rows, so spacing is decided in one place.

## Deliberately not done / known limits

1. It holds laid rows, not source text, so a segment's rows cannot answer a second layout at another width.
2. It does not decide the budget or when to fetch; it reports the window it kept and which content it lacks, and leaves the ask to the caller.
