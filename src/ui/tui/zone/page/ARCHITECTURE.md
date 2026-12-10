# page — architecture

## 1. Dependency boundary

1. Inward: only the terminal size a page was started with.
2. Outward: the shared text helpers for a dashed edge, a labeled edge, a row and a clip, the theme for the fixed inks and the live accent, and the width crate for display columns.
3. Forbidden: any zone, the wire, the session, and any row type. A row's matchable text arrives as a closure, so this region never names a field of one.
4. Callers: the three filtered pages draw inside this chassis and hold one list column each; the chat area does not, because its border belongs to the transcript rather than to a page.

## 2. Inside

1. The chassis takes finished lines and places them in one fixed vertical order, so a page states content and this region alone decides where it goes.
2. A row budget is computed once and drawn by the same function that computed it, so a page can never size itself by one answer and be given another.
3. Air is granted from the bottom up — the keys first, then the caption, then the note — and only while the body keeps its floor, so a short terminal loses decoration before it loses data.
4. The list column keeps the rows, the reader's filter words, the indices the filter keeps, the cursor and the window; replacing the list and editing the words are two calls, and only the second resets the window.
5. Nothing here draws a scrollbar, aligns a block, or counts pages: a page owns its window and its position.