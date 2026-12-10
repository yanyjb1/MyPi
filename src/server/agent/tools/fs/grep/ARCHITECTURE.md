# grep — architecture

## Dependency boundaries

1. It depends on the language layer for every structural fact — the line table, a language's relation index, what parses, the stains a file's own language prints and the rule one directory's source tree follows; labels are opaque here and no language is special-cased, and it never re-derives a syntax or a piece boundary of its own.
2. It holds at most two roots — the session's own directory, and the first-level temp-dir directory a scope entry names — prints every path relative to the root it was read against, and never searches above a root.
3. It depends on the tool contract for the density caps and the read stamp, and on the workspace for the call's own directory and a lenient canonicalize of scope paths.
4. It never writes: the read stamp is the only trace it leaves, and a displayed file becomes editable only through that stamp.

## Internal roles

1. **The face** owns the call: it reads the parameters, resolves the scope once into at most two roots and their entries, runs the one walk, asks the answer for text, and stamps what was shown.
2. **The walk** owns the search: each named entry resolved once into a literal directory and an optional pattern, the matcher, the parallel file collection, and the grouping of hits into items.
3. **The answer** owns the showing: the header, the language's relation block, the tier judgment, the three densities, the footer, the read stamps, and the coordinate memo each drawn line carries.

## Flow

1. A call arrives, the scope is resolved into at most two roots and each entry into a literal directory with an optional pattern.
2. That pattern filters the file list the sorter already walked, the matched files are collected in parallel, and their hits are grouped into items.
3. The item count picks the density tier, the answer draws the items at that density, and every file whose lines were drawn is stamped read.

## Must stay in step

1. A span rides only on a line the answer drew and keeps the file's own 1-based line number, so a folded or skipped line carries no coordinate.
2. The display caps, folding and prose stay here and never leak into the language layer, which answers structure alone.
