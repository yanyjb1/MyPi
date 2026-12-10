# r — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, its checker and its test run.
3. It answers the registry's contract with a line table, its own shape, relations, a parser, a formatter, a checker and tests.
4. It names no graph facts, so read shows no module view for its files and a directory of R files is no source tree of its own.

## Internal roles

1. The registration: its name, suffixes, table, kinds, symbols, source flag, parser, formatter, checker, tests and stainer; no graph.
2. The sorter: the byte order mark dropped, comments and strings blanked, a backtick name kept as code, and the file's own level with its bindings and calls.
3. The stainer: comments, quotes and backtick names, numbers, keywords, calls and operators.
4. The symbol index: a lone name's declarations at the file's own level.
5. The parser, formatter, checker and tests: one air verdict, the text air sets, lintr's report and one test run, over a shared program lookup.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what relations matches.
2. The parser, the checker and the test run find their programs the same way: beside this executable, then on PATH.
3. A derived test path is asked for once, however many spellings of the suffix reach the same file.
4. A project that will not load sends its own failure word, and the test support reads it before it counts any block.
