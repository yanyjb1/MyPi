# sh — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool or crate outside it names it beyond the registry.
2. It uses the shared process gate for its parser, formatter and checker.
3. It names no source directory: a directory that holds a script outright is a source tree of its own.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The symbol index and the graph facts answer relations and module edges from this language's own reading.
5. The parser, formatter and checker drive the language's own toolchain and read its answers into the shared verdicts.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what the symbol index matches.
2. The scan's literals and its code are the same width line for line, so the block pairing and the painting never disagree.
3. A heredoc's body is owed from the line after the one that named it, and both the sorter and the stainer rely on that count.
4. The dialect read off a text's first line names the program the parser, formatter and checker hand it to, and the three suffixes share one sorter.
