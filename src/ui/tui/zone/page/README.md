# page — the full-screen chassis

This region owns the single frame every full-screen page draws inside, and the single list column a filtered page keeps for its rows. It does not decide what a page says, which keys it answers, what a row means or how a row is painted; a page hands over finished words and lines, and this region places, clips, centers and budgets them.

## 1. Design

The frame fixes one vertical order for every page, so the reader always meets the page's own words, then its data, then its keys in the same place; only the page's own content changes from one page to the next. A page never draws its own border.

The list column keeps only the rows, the reader's filter words, the filtered subset, the cursor and the window — the small amount of state a reader's position needs — and nothing about keys, colors or meaning.

## 2. Design intent (frame)

1. One frame, many pages: the edges, the head, the filter box and the keys are the same everywhere; only the content differs.
2. No page keeps its own arithmetic: the row budget, the blanks, the margins and the clipping are shared rules, so a page can never miscount and push its last row off the screen.
3. Words, not colors: a key hint carries text; this region alone decides that keys are bright and their descriptions dim.
4. Wrapping first, dropping last: hints wrap before any is dropped, so a narrow terminal costs the body a row before it costs the reader a key.
5. Air is bought, not assumed: blanks are granted to blocks only while the body keeps its floor, and two blocks that meet share the one blank between them, so a short terminal keeps its data and never doubles a gap.

## 3. Design intent (list column)

1. One column, one owner: filtering, clamping the cursor and keeping the window on it are one rule, so a page that restated them would eventually restate them differently.
2. Replacing the list is one call: a page whose rows are rebuilt from live data and a page whose rows arrive whole say the same thing; neither tracks a count to decide when to recompute.
3. The window is not reset by a refresh: only the reader's own edits send it back to the top, so a list that grows underneath the reader does not jump.

## 4. Deliberate limits

1. A page without a filter takes no filter box; there is no mode that hides the box after the fact.
2. Neither the frame nor the list column draws a scrollbar; a page owns its window and tells them only what fits.
3. The frame takes no alignment setting: a page's own words center, data rows keep their left edge.
