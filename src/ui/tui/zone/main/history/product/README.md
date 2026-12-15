# product — a block into its laid form

## Responsibility boundary

This layer turns one block into its laid form at a width — segments when the content is open text that still grows, fixed rows when it is settled — resolving its exchange partner and its compaction phase first. It does not own the numbering, does not hold the screen window, does not fetch, and does not decode frames.

## Design intent

1. One block, one product: segments for text that keeps arriving, fixed rows for content laid once at a width.
2. A product is dropped, not patched, when the content, the width or the fold budget moves; the next draw rebuilds it from source.
3. The block kind decides the renderer, and an exchange resolves to both halves before either is drawn, so a card draws the call and its result as one.
4. A tool card draws what the tool's memo carries, or falls back to the result text when the tool hands back no memo.

## Deliberately not done / known limits

1. It hands segments or rows upward; turning segments into styled screen lines and deciding the spacing between them belongs to the prefetch layer.
2. A truncated result's full text lives in the artifact store, so a card previews only what the block carries.
3. A writer's card previews the text that landed but has no old file to diff against.
