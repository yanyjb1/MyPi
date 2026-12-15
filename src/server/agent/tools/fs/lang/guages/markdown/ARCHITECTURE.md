# markdown — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its note graph feeds the module graph, and the narration is this language's own.
3. It reads file names through the shared loader's name index, which walks a root once per loader.

## Internal roles

1. The registration binds this language's facts and stainer to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The note graph reads a reference from a note's own text and answers the file, or the part of a file, it lands on.
4. The stainer turns one text into the spans a front end paints; a fenced body is handed to the language the fence names.

## Invariants

1. The reference scan and the sorter agree on what a fenced block is, so a reference inside one is never read.
2. A reference's landing file and the name index agree: a name is a stem, and every stem match is its own edge.
3. A reference naming a heading admits the note only when that heading is one of the parts being shown.
