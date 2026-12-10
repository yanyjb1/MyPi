# pwsh — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool or crate outside it names it beyond the registry.
2. It uses the shared process gate for its parser, formatter, checker and tests.
3. It answers the registry's contract with a line table, its own shape, symbols, graph facts, a parser, a formatter, a checker and stains.
4. It names no source directory: a directory that holds one of its files outright is a source tree of its own.

## Internal roles

1. The registration: its name, suffixes, table, shape, symbol index, graph facts, source flag, parser, formatter, checker, tests and stainer.
2. The sorter: one scan that cuts comments, strings, here-strings and subexpressions out and pairs braces into spans, building the functions, classes, enums, comment runs and long-body blocks.
3. The graph facts and symbol index: the folder as a unit, the subfolders it declares, the definitions a file exposes, the dot-source, import and using-module edges, and one name's declarations.
4. The parser, formatter, checker and tests: one in-process verdict, the formatted text, PSScriptAnalyzer's report, and the Pester runs, over a shared program lookup.
5. The stainer: the scan's literals plus the code between them, painted with one head flag carried across lines.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what the symbol index matches.
2. The scan's literals and its code are the same width line for line, so the brace pairing and the painting never disagree.
3. A here-string's body is owed from the line after its opener, and the scan and stainer both count those lines.
4. The three suffixes share one sorter, so none changes a structure the table reads; a manifest is read for its shape and never run.
