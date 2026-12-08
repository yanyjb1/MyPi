# python — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

- `mod.rs` — the language's registration: its name, its source directories, its suffixes, its table, its kinds, its symbols, its graph, its source flag, its parser, its formatter, its checker, its tests and its stainer.
- `outline.rs` — the line table and the structural scan: block heads, indentation ends and the blocks inside a long definition; comments and strings blanked out, brackets tracked so a folded line is known.
- `highlight.rs` — the stainer: comments, prefixed and triple strings, numbers, keywords, calls and types, each in UTF-16 units on its own line.
- `parse.rs` — the parser: one `ruff` verdict on a text, and the one line it names when the text does not parse.
- `format.rs` — the formatter: `ruff` sets a text under the name it would have on disk, the text a commit writes back.
- `symbols.rs` — the symbol index: class and module members, a lone name's declarations.
- `graph.rs` — the module graph: the project domain, packages as units, their members, exports, edges and forwarding; and the module view's narration.
- `check.rs` — the checker: the project unit, ty's report, ruff's findings, and how a missing program degrades.
- `test.rs` — the test support: the tests a line range declares, their node paths and one run.

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser, checker and test run.
- Answers the registry's contract: the line table, the language's own shape, relations, graph facts, parser, checker and tests.
- The graph facts feed the module graph; the narration is the language's own.
- `check.rs` holds the program lookup the parser and the test support share.