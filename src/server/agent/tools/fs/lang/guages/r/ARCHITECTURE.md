# r — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, its checker and its test run.
3. It names no graph facts, so read shows no module view for its files and a directory of R files is no source tree of its own.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The symbol index answers relations from this language's own reading.
5. The parser, formatter, checker and tests drive the language's own toolchain and read its answers into the shared verdicts.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what relations matches.
2. The parser, the checker and the test run find their programs the same way: beside this executable, then on PATH.
3. A derived test path is asked for once, however many spellings of the suffix reach the same file.
4. A project that will not load sends its own failure word, and the test support reads it before it counts any block.
