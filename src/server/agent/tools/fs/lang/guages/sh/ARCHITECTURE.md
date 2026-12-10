# sh — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool or crate outside it names it beyond the registry.
2. It uses the shared process gate for its parser, formatter and checker.
3. It answers the registry's contract with a line table, its own shape, symbols, graph facts, a parser, a formatter, a checker and stains.
4. It names no source directory: a directory that holds a script outright is a source tree of its own.

## Internal roles

1. The registration: its name, source directories, suffixes, table, shape, symbol index, graph facts, source flag, parser, formatter, checker and stainer; no tests.
2. The sorter: one scan that cuts comments, quotes, substitutions and heredocs out and pairs the words that open and close a block, building the functions, comment runs and long-body blocks.
3. The graph facts and symbol index: the folder as a unit, the subfolders it declares, the functions a script exposes, the source edges, and one name's declarations.
4. The parser, formatter and checker: one dialect verdict, the text shfmt sets and shellcheck's report, over a shared program lookup.
5. The stainer: the scan's literals plus the code between them, with one mood carried across lines so a word after a reserved word or a pipeline paints as a command.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what the symbol index matches.
2. The scan's literals and its code are the same width line for line, so the block pairing and the painting never disagree.
3. A heredoc's body is owed from the line after the one that named it, and both the sorter and the stainer rely on that count.
4. The dialect read off a text's first line names the program the parser, formatter and checker hand it to, and the three suffixes share one sorter.
