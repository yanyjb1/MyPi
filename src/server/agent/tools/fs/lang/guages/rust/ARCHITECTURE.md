# rust — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

- `mod.rs` — the language's registration: its name, its source directories, its suffixes, its table, its kinds, its symbols, its graph, its source flag, its parser, its formatter, its checker, its tests and its stainer.
- `outline.rs` — the line table and the structural scan: head words, key-line passes and head templates; comments and literals cut out, braces paired and closing lines found.
- `highlight.rs` — the stainer: comments, raw and byte strings, chars, numbers, keywords, macros, calls and types, each in UTF-16 units on its own line.
- `parse.rs` — the parser: the edition from the nearest manifest that names one, one `rustfmt` verdict on a text, and the one line it names when the text does not parse.
- `format.rs` — the formatter: `rustfmt` sets a text under the crate's own edition, the text a commit writes back.
- `symbols.rs` — the symbol index: type and module members, a lone name's declarations and impl blocks.
- `graph.rs` — the module graph: units, declarations, exports, edges, the source domain and the module view's narration.
- `check.rs` — the checker: the build unit, its diagnostics and their placement.
- `test.rs` — the test support: the tests a line range declares, their full paths and one run.

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser, checker and test run.
- Answers the registry's contract: the line table, the language's own shape, relations, graph facts, parser, checker and tests.
- The graph facts feed the module graph; the narration is the language's own.
- A dual-track unit is its directory: the file lookup and a parent's declaration agree on that, so the view prints it as a hub and reads its references from the files under it.