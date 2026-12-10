# rust — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, checker and test run.
3. It answers the registry's contract with a line table, its own shape, relations, graph facts, a parser, a formatter, a checker and tests.
4. The graph facts feed the module graph, and the narration is the language's own.

## Internal roles

1. The registration: its name, source directories, suffixes, table, kinds, symbols, graph, source flag, parser, formatter, checker, tests and stainer.
2. The sorter: head words, key-line passes and head templates, with comments and literals cut out and braces paired.
3. The stainer: comments, raw and byte strings, chars, numbers, keywords, macros, calls and types, each in UTF-16 units on its own line.
4. The symbol index and graph facts: type and module members, the build unit, declarations, exports, edges and the module view.
5. The parser, formatter, checker and tests: the edition from the nearest manifest, one rustfmt verdict, the text rustfmt sets, the diagnostics and their placement, and one test run.

## Invariants

1. A unit's directory is what the file lookup and a parent's declaration agree on, so the view prints it as a hub and reads its references from the files under it.
2. A rustfmt verdict is read for judgement alone: what it lays out is thrown away and the written file keeps the lines the model sent.
3. The narration of a neighbourhood is this language's own, not the default.
