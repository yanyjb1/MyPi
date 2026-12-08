# ts — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

- `mod.rs` — the language's registration: its name, its source directories, its suffixes, its table, its shape, its symbol index, its graph facts, its source flag, its syntax gate, its formatter, its checker, its tests and its stainer.
- `outline/` — the read of a text and the line table built on it. `scan.rs` cuts comments, strings, templates and regular expressions out with their own width left as blanks and records every literal; `sort.rs` pairs braces into spans and builds the table — the declarations of a file, their spans and own text, the comment runs, the members of a class or an interface body, the declarations inside a namespace, and the braces inside a long function or method; `mod.rs` is what the rest of the crate reaches: the table, the shape, the suffix list, the read and the named.
- `graph.rs` — the graph facts: the project root, the file as a unit, the modules a file imports as its territory, the exported declarations it offers, the project as a search domain, and the neighbourhood as this language narrates it.
- `symbols.rs` — the symbol index: one name's declarations, read from the table's named pieces.
- `parse.rs` — the syntax gate: one biome round trip on stdin under the one configuration standing above the file, remembered by content and path, the configuration lookup, and the program lookup the formatter and the checker share.
- `format.rs` — the formatter: the text as biome sets it under the project's own configuration.
- `check.rs` — the checker: the project's own compiler for its type errors and biome for its lint, with the program lookup for `node`.
- `test.rs` — the test support: the `it`, `test` and `specify` heads a file declares on a line range, the run that filters those names, and the reader that turns the runtime's report into faults.
- `highlight.rs` — the stainer: the read's literals plus the code left between them, painted as comments, strings, keywords, types, functions, numbers, operators and punctuation.

## Relations

- Registered in `lang`'s language list; no tool or crate outside `ts` names it beyond the registry.
- Uses the shared process gate for its syntax gate, its formatter, its checker and its tests.
- Answers the registry's contract: the line table, the language's own shape, symbols, the graph facts, the gate, the formatter, the checker and the stains.
- `parse.rs` holds the biome lookup and the diagnostic reader `format.rs` and `check.rs` share.
- `check.rs` holds the `node` lookup `test.rs` shares.

## Must stay in step

1. A piece's label ends in the kind `shape` answers to, and the name before it is what `symbols` matches. One side reading a label the other does not write finds nothing.
2. The scan's literals and its code are the same width, char for char: the sorter pairs braces from the code alone and the stainer paints the literals at the columns the scan recorded.
3. A specifier is a piece only when its own statement carries it: the table asks the raw line for the module it names, and the graph joins the same statement and reads the same spelling.
4. A member is a piece only at the body's own depth of a class or an interface, and a declaration at the file's own depth or a namespace's; a line deeper than that belongs to whoever body holds it.
5. A diagnostic reaches the write it belongs to by the name its judge gives that file, made relative to the project root by one function both judges use.
6. Only `.ts`, `.mts` and `.cts` are claimed, so a `.tsx` file is another language's affair and no sorter here reads it.
7. A file is read under the one biome configuration standing above it, and a path that configuration excludes is a refusal, never a pass.