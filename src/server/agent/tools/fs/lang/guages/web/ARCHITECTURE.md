# web — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, checker and formatter.
3. Its sorters, graph and symbols are reached through one outline door, so a page, a stylesheet and a script each keep their scan to themselves.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; it names no tests.
2. The sorters dispatch on the suffix, one per file kind, and each turns its kind into the line table the tools read.
3. The stainer is one walk the three kinds share, each reading the kind its own suffix names.
4. The graph, symbols and checker answer the page root, one file per unit, the edges the three kinds write, one DOM anchor read from all three kinds at once, and biome's lint report.
5. The parser and formatter drive one biome round trip that judges a text, while a commit writes what the repository already decided its files read like.

## Invariants

1. The suffixes are one language: splitting a kind into a language of its own ends the three-way anchor index.
2. A page's root is the nearest ancestor serving an index page, read from the graph for both the up walk and the checker's unit.
3. Every tag the sorter pairs must close in the table it builds; a page that never closes an element owns the rest of the file.
4. A file is handed to biome under its own name, and a path its configuration excludes is said aloud, never counted as a pass.
