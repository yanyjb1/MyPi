# notebook — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, formatter and checker, and the shared verdict shapes for their answers.
3. It answers the registry's contract with a line table, its own shape, a parser, a formatter and a checker; it declares no graph, symbol index or tests.
4. It names no other language: its program lookup is its own copy.

## Internal roles

1. The registration: its name, its one suffix, its sorter, its parser, its formatter, its checker and its stainer.
2. The sorter: each cell's kind, the lines its braces open and close on, and the file line every row of its source stands on.
3. The parser, formatter and checker: ruff's verdict, the code cells it sets, and how a cell row becomes a file line.
4. The stainer: the document's own keys, strings, numbers and literals, since a notebook is one JSON text.

## Invariants

1. One scan decides a cell's lines: the table numbers pieces by it, and the parser and checker turn ruff's cell rows into file lines by it.
2. A cell counts from one both here and in ruff's report, so a change to that counting breaks the checker's placement and the item headers at once.
3. The parser and the checker name a cell the same way, so a model reading one can find the other.
