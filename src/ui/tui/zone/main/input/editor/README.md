# editor — the draft's text

## Responsibility boundary

This subsystem owns the draft's text and everything derived from it: the character buffer, an insertion-point cursor, the undo/redo history, the collapsed form of large pastes, and a ring of recently submitted lines. It is the only part of the input zone that mutates text; it does not decide what a key means or where a line goes.

## Design intent

1. One owner of text: the cursor, undo snapshots, paste markers and history all sit beside one character buffer, so no other part can leave them out of step.
2. Coalesced undo: consecutive single-character typing folds into one step within a short window while every other edit stands alone, so undo matches how a person thinks about typing.
3. Pastes collapse, not vanish: a large paste becomes a single atomic marker in the buffer and expands to its full content only when the line is submitted; edits span the whole marker so it never splits.
4. Word motion without a dictionary: movement stops at hard separators and at script changes, giving usable motion across mixed text without per-language rules.
5. History is recall, not storage: the ring restores earlier lines for browsing and a fresh edit ends browsing; it never persists.

## Deliberately not done / known limits

1. Undo depth and paste thresholds are fixed bounds; exceeding them drops the oldest entries rather than growing without limit.
2. Word boundaries follow a fixed separator set, so unusual scripts may move in coarse steps.
3. Submission history lives only for the process.
