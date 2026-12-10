# hub — architecture

## 1. Dependency boundary

1. Inward: the zone contract and nothing else — the kinds it hears, the claims it makes, the size, the outcome, and the shared palette.
2. Outward: the shared page chassis and picker for layout, the action vocabulary for what a key means, and the display text layer for the words it says. It reads one conversation's own answers and no other zone's state.
3. Forbidden: the agent loop, the database, the note of what a job means, and any other zone. It decides nothing about a child beyond the blocks the structure says exist.

## 2. Inside

1. One zone holds the whole page: the conversation it lists, the child the preview follows, that child's structural window and the blocks in hand, the ranges asked for and unanswered, the cursor, and the language.
2. The list and the preview are two separate witnesses: the list is a fact about the outside and is refetched, while the preview is a window into one child and grows only when the reader moves.
3. Reading is three answers — the child list, a structure, a range of blocks — and each is accepted only when it echoes the conversation or the child it is about.
4. A key moves either the list or the preview, whichever holds the attention; the preview leaves first on a back press, and the page leaves on the next one.
5. The clock belongs to the page, not to the frame loop: it is named only while a child runs or a preview is open, and an idle page asks nothing.