# grep — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

1. `mod.rs` — module declarations and the tool export.
2. `tool.rs` — the tool's face: its parameters, the one walk and the one-line history summary.
3. `scan.rs` — the walk: the roots a call stands in, the entries a call named resolved once into a literal directory and an optional pattern, the matcher, the parallel file collection and the item grouping.
4. `render.rs` — the answer: header lines, the relation block, the tier judgment, the three densities, the footer, the read stamps and the memo of coordinates each drawn line carries.

## Relations

- Depends on `fs/lang` for every structural fact: the line table, the language's own relation index, the stains each file's own language prints, and the rule one directory's source tree follows. Labels are opaque strings here; no language is special-cased.
- Holds at most two roots: the session's own directory, and the first-level directory under the temp dir that a scope entry names. Every printed path is relative to the root it was read against, and no path above a root is ever searched.
- Depends on the tool contract for the tier caps and the read stamp; the loop fills both from config when it books a session.
- Depends on `fs::workspace` only for a lenient canonicalize of scope paths.
- Consumed by the engine and the registry like every tool; nothing reaches into grep's internals.
- Kept in step with `fs/lang`: the sorter answers the table, grep answers the showing — display caps, folding and prose never leak into `lang`. A span rides only on a line the answer drew, and it keeps the file's own 1-based line number, so a folded or a skipped line carries no coordinate.