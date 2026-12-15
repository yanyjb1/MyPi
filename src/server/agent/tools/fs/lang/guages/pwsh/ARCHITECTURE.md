# pwsh — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool or crate outside it names it beyond the registry.
2. It uses the shared process gate for its parser, formatter, checker and tests.
3. It names no source directory: a directory that holds one of its files outright is a source tree of its own.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read, its braces becoming pieces.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The symbol index and the graph facts answer relations and module edges from this language's own reading.
5. The parser, formatter, checker and tests drive the language's own toolchain and read its answers into the shared verdicts.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what the symbol index matches.
2. The scan's literals and its code are the same width line for line, so the brace pairing and the painting never disagree.
3. A here-string's body is owed from the line after its opener, and the scan and stainer both count those lines.
4. The three suffixes share one sorter, so none changes a structure the table reads; a manifest is read for its shape and never run.
