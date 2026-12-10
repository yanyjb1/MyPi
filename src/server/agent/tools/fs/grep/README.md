# grep

Structural and text search across the source, config and document trees a call stands in, answered as numbered hits inside the smallest piece holding each; every file it shows is stamped read so a write tool may follow.

## 1. Design intent

1. The sorter owns structure and this tool owns the showing: what a language holds, how its pieces nest and what parses come from the language layer, while density, folding and prose live here and never leak back.
2. A scope pattern narrows a file list, it never walks: an entry's pattern only filters the list the sorter already produced, so naming a scope adds no second look at the disk.
3. A number is a line a write tool may name: only key lines and hit lines are numbered, so a number fed back to an edit always lands on a line that edit names.
4. The item is the unit of everything: counting, drawing and folding all speak in items, and a file's item count is what the density tiers weigh.
5. Density is the only dial: the finer tiers never cut a line for length, and the coarsest trades detail for one fixed row budget.

## 2. Boundaries

1. It only reads; its one lasting effect is the read stamp left on each file whose lines it drew, never a write to the file itself.
2. Every hit belongs to exactly one item — the smallest piece holding its run of nested hits — so pieces that merely stand side by side never merge and a hit no piece holds is its own.

## 3. Deliberately not done

1. It does not read through a macro, an include, a path attribute or a derive: such a hit still counts, only its breadcrumb stays coarser.
2. It does not measure its answer past the coarsest tier's fixed room; the finer tiers draw every chosen line whole and never truncate.
