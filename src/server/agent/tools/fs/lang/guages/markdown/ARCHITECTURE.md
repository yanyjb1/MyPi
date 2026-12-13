# markdown — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It answers the registry's contract with a line table, its own shape and the note graph; it declares no parser, checker or tests.
3. The graph facts feed the module graph, and the narration is this language's own.
4. It reads file names through the shared loader's name index, which walks a root once per loader.

## Internal roles

1. The registration: its name, its suffixes, its table, the note graph, the source flag and the stainer.
2. The sorter: front matter, headings and their reach, fences, lists, quotes, HTML blocks, and the prose no piece covers as one piece per paragraph; a heading is drawn and everything else is veiled.
3. The note graph: a reference read from a note's own text, the file it lands on, whether a heading-bearing reference admits a part, and the graph's narration.
4. The stainer: headings, quote and list marks, emphasis, links and inline code; a fenced body is handed to the language the fence names.

## Invariants

1. The reference scan and the sorter agree on what a fenced block is, so a reference inside one is never read.
2. A reference's landing file and the name index agree: a name is a stem, and every stem match is its own edge, never one edge with several targets.
3. A reference naming a heading admits the note only when that heading is one of the parts being shown, so a fragment lists only the notes that name what it shows.
