# notebook — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, formatter and checker, and the shared verdict shapes for their answers.
3. It names no other language: its program lookup is its own.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read, each cell's braces becoming its piece.
3. The stainer turns one text into the spans a front end paints.
4. The parser, formatter and checker drive ruff and turn a cell row into a file line the tools can name.

## Invariants

1. One scan decides a cell's lines: the table numbers pieces by it, and the parser and checker turn ruff's cell rows into file lines by it.
2. A cell counts from one both here and in ruff's report, so a change to that counting breaks the checker's placement and the item headers at once.
3. The parser and the checker name a cell the same way, so a model reading one can find the other.
