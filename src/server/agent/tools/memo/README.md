# memo, todo, context

The record family holds the durable side of a session's working memory—the notes a user shares, the checklist the model keeps, and the history of calls—and describes each as a structured answer a front end draws. It owns what a record means and how a tool describes it; it never persists, replays or renders anything itself.

## 1. Design intent

1. **The tool describes, the loop stores.** A note write hands the loop one effect landed with its result block, so the tool never holds a store handle.
2. **The checklist is replayed, not kept.** Its state is the sum of recorded calls from the newest reset, so the tool stores no list of its own.
3. **The answer is what is drawn.** Every read answers structured JSON beside its text, and the front end draws that side rather than parsing prose.
4. **History is read back, not kept.** A listing is queried from what was recorded, and a long one becomes a file rather than an unbounded block.

## 2. Deliberately not done / known limitations

1. A note is written current-scope only; a global note is read, never written.
2. A checklist is replaced whole, and the numbers it prints are positions a later tick refers to, so nothing is merged item by item.
3. A note's body carries only the coordinates of its lines; the tool renders no other styling.
4. History is not cached: every read reconstructs its answer from what the session recorded.
