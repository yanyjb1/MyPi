# typst — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its checker, and the shared verdict shapes for its answers.
3. Its graph facts feed the module graph, and the narration is this language's own.
4. It names no source directory: any folder holding a typ file is a source tree of its own.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; it declares no formatter or tests.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints.
4. The symbol index and the graph facts answer relations and module edges from this language's own reading.
5. The parser is a pure-text balance gate, and the checker drives one compile per written file and reads its diagnostics into the shared verdicts.

## Invariants

1. The parser, the sorter and the stainer agree on what a fence is, so a body inside one is neither read as a directive nor painted as one.
2. The graph facts and the symbol index read one `#let` the same way, so every offered name is one the relation answers.
3. A diagnostic is matched to a write by the name the checker shows, so the checker and the batch name a file the same way.
