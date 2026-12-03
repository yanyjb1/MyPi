# graph — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

1. `mod.rs` — module declarations and the entries' re-exports.
2. `types.rs` — the shared shapes: units, declarations, edges, children and one neighbourhood.
3. `builder.rs` — turning facts into a neighbourhood: the unit a file belongs to, unit lookup, child expansion, size, incoming/outgoing and declared-by.
4. `loader.rs` — the one read-only disk door, and the session's cache behind it: a text, its line table and a listing answer again only while the disk still looks as they did, and are held within one byte budget, the least recently asked for let go first; the walks over the whole tree — one path's kind, a directory's files, a name index and a source tree — last one batch and are forgotten when the next starts, or whenever the batch writes a file.
5. `importers.rs` — the upward search: the deadline, whole-level drops and the boundary.
6. `view.rs` — the default narration and its printing parts: relative paths, plurals, clipping, headings, node/edge/boundary lines and grouped importers.

## What it talks to

- **The language's module facts**: as callbacks, handed the session's loader. A language names a path and reads nothing itself; this layer never names a language.
- **The language's suffixes**: the suffixes a walk may read, so foreign files are never parsed.
- **The row shape every narration answers.**
- **`read` and `grep`**: both decide when to build, both hand over the session's one loader, and both keep their own memory of what was shown.

## Must stay in step

1. The boundary's fields and a language's scan line: the fields a view needs to say why a walk ended must stay in one answer.
2. A unit and the fine file it lands on: incoming matching uses the unit, child dependencies use the file. Collapsing one into the other loses either the unit count or the sibling names.
3. The walk's suffix filter and the registry's suffixes: a language that answers for a pointer but is not in the language list would walk every file.
4. Every fact that reaches the disk takes the loader, and no language probes the disk or reads a file itself: a callback that enumerates a directory or tests a path itself does so once per call instead of once per session.
5. Every write into the tree says so: a file put on disk without the loader forgetting it answers the next reader with what stood there before the write, and a shell that changes the tree without clearing the loader answers the same way. A walk kept past the batch that made it answers the same way, since nothing watches the tree between batches.
6. Every move of the session's directory clears the loader: a cache built against the tree it left answers nothing about the tree it entered.