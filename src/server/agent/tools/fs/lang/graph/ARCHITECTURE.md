# graph — architecture

## Dependency boundaries

- A language supplies its module facts as callbacks handed the session's loader; it names a path and reads nothing itself, and this layer never names a language.
- The suffixes a walk may read come from the registry, so foreign files are never parsed.
- `read` and `grep` decide when to build and hand over the session's one loader; each keeps its own memory of what was shown.
- Every fact that reaches the disk takes the loader; no language probes the disk or reads a file itself.

## Internal roles

- The loader: the one read-only disk door and the batch's shared cache, and a pinned view that answers one path with a given text so a fragment is read without touching the disk.
- The builder: turning a subject — a text, its path and the scope it speaks for — into one neighbourhood: the unit it belongs to, child expansion, size, outgoing, declared-by, and the incoming it admits.
- The importer walk: the upward search one directory at a time, the deadline, whole-level drops and the boundary.
- The view: the default narration — relative paths, plurals, clipping, headings, node/edge/boundary lines and grouped importers.

## Invariants

- The subject's own text speaks for the unit's own facts, while only the walk beyond it reads the disk, so a fragment's neighbourhood is its own and never borrows the whole file's.
- A scoped subject admits only the incoming edges a language names as one of its parts; a language that decides nothing admits none, so a fragment never claims an importer it cannot justify.
- The boundary's fields and a language's scan line stay in one answer, so a view can say why a walk ended.
- Incoming matching uses the unit while child dependencies use the fine file; collapsing one into the other loses either the unit count or the sibling names.
- Every write into the tree is told to the loader and every move of the session's directory clears it, and no walk outlives its batch, so no stale answer outlives the tree it spoke for.
