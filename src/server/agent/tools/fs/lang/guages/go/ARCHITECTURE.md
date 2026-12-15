# go — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser, checker and test run reach their programs through the shared process gate, and their answers carry the shared verdict shapes.
3. Its graph facts feed the module graph; the narration is the machine's default.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The symbol index and the graph facts answer relations and module edges from this language's own reading.
5. The parser, formatter, checker and tests drive the language's own toolchain and read its answers into the shared verdicts.

## Invariants

1. The checker and the tests share the module unit and the path naming a fault hangs by.
2. A gofmt verdict is read for judgement alone: the text it lays out is thrown away and the written file keeps the lines the model sent.
3. The narration is the machine's default; this language supplies no view of its own.
