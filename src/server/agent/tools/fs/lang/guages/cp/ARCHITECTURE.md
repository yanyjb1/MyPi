# cp — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser and its checker.
3. Its graph facts feed the module graph.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The symbol index and the graph facts answer relations and module edges from this language's own reading.
5. The parser, formatter and checker drive the language's own toolchain and read its answers into the shared verdicts.

## Invariants

1. A preprocessor line is blanked before braces are counted and the database is read for include directories alone, so neither the table nor the graph trusts a macro body to balance.
2. The parser and the checker name the same standard and the same include directories, so a text the parser accepts is one the checker can read.
3. A unit is one file, so a header's own declarations are its own exports and nothing here aggregates a directory.
4. A checker handed no command has judged nothing and says so: only a run that read the file can answer clean.
