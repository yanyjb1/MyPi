# graph — architecture

## Dependency boundaries

- A language supplies its module facts as callbacks handed the session's loader; it names a path and reads nothing itself, and this layer never names a language.
- The suffixes a walk may read come from the registry, so foreign files are never parsed.
- `read` and `grep` decide when to build and hand over the session's one loader; each keeps its own memory of what was shown.
- Every fact that reaches the disk takes the loader; no language probes the disk or reads a file itself.

## Internal roles

- The loader: the one read-only disk door and the batch's cache — a text, its line table and a listing answer again only while the disk still looks as they did.
- The builder: turning facts into one neighbourhood — the unit a file belongs to, child expansion, size, incoming/outgoing and declared-by.
- The importer walk: the upward search one directory at a time, the deadline, whole-level drops and the boundary.
- The view: the default narration — relative paths, plurals, clipping, headings, node/edge/boundary lines and grouped importers.

## Invariants

- The boundary's fields and a language's scan line stay in one answer, so a view can say why a walk ended.
- Incoming matching uses the unit while child dependencies use the fine file; collapsing one into the other loses either the unit count or the sibling names.
- Every write into the tree is told to the loader and every move of the session's directory clears it, so no stale answer outlives the tree it spoke for.
- No walk outlives its batch, so none answers for a tree another batch changed.
