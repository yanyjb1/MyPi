# python — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, checker and test run.
3. It answers the registry's contract with a line table, its own shape, relations, graph facts, a parser, a formatter, a checker and tests.
4. The graph facts feed the module graph, and the narration is the language's own.

## Internal roles

1. The registration: its name, source directories, suffixes, table, kinds, symbols, graph, source flag, parser, formatter, checker, tests and stainer.
2. The sorter: block heads, indentation ends and long-body blocks, with comments and strings blanked and brackets tracked.
3. The stainer: comments, prefixed and triple strings, numbers, keywords, calls and types, each in UTF-16 units on its own line.
4. The symbol index and graph facts: class and module members, the project domain, packages as units, exports, edges and forwarding.
5. The parser, formatter, checker and tests: one ruff verdict, the text ruff sets, ty's and ruff's reports, and one test run, over a shared program lookup.

## Invariants

1. The parser, the checker and the tests find their programs the same way.
2. A ruff verdict is read for judgement alone: what it lays out is thrown away and the written file keeps the lines the model sent.
3. The narration of a neighbourhood is this language's own, not the default.
