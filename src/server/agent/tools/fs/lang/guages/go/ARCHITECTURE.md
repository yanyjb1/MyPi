# go — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, checker and test run.
3. It answers the registry's contract with a line table, its own shape, relations, graph facts, a parser, a formatter, a checker and tests.
4. The graph facts feed the module graph; the narration is the machine's default.

## Internal roles

1. The registration: its name, source directories, suffixes, table, kinds, symbols, graph, source flag, parser, formatter, checker, tests and stainer.
2. The sorter: head words, grouped declarations, comment blocks, block heads inside a long function, with comments and literals cut out and braces and parens paired.
3. The stainer: comments, raw strings, runes, numbers, keywords, calls and declared types, each in UTF-16 units on its own line.
4. The symbol index and graph facts: a package's declarations, a type's members, packages as units and the module domain.
5. The parser, formatter, checker and tests: one gofmt verdict, the text gofmt sets, the build and vet streams, and the test run.

## Invariants

1. The checker and the tests share the module unit and the path naming a fault hangs by.
2. A gofmt verdict is read for judgement alone: the text it lays out is thrown away and the written file keeps the lines the model sent.
3. The narration is the machine's default; this language supplies no view of its own.
