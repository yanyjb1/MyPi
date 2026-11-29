# rust — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

| file | holds |
|---|---|
| `mod.rs` | the language's registration: its name, suffixes, table, kinds, relations, graph facts, source flag, parser, checker, tests and stainer |
| `table.rs` | the line table: head words, key-line passes and head templates |
| `scan.rs` | the structural scan: comments and literals cut out, braces paired and closing lines found |
| `relations.rs` | the relation index: type and module members, a lone name's declarations and impl blocks |
| `facts.rs` | the graph facts: units, declarations, exports, edges and the source domain |
| `view.rs` | the module view's narration |
| `test.rs` | the test support: the tests a line range declares, their full paths and one run |
| `check.rs` | the checker: the build unit, its diagnostics and their placement |
| `format.rs` | the parser: the edition from the nearest manifest that names one, one `rustfmt` verdict on a text, and the one line it names when the text does not parse |
| `highlight.rs` | the stainer: comments, raw and byte strings, chars, numbers, keywords, macros, calls and types, each in UTF-16 units on its own line |

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser, checker and test run.
- Answers the registry's contract: the line table, the language's own shape, relations, graph facts, parser, checker and tests.
- The graph facts feed the module graph; the narration is the language's own.
- A dual-track unit is its directory: the file lookup and a parent's declaration agree on that, so the view prints it as a hub and reads its references from the files under it.