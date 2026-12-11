# web — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser, checker and format.
3. It answers the registry's contract with a line table, its own shape, symbols, a graph, a parser, a formatter and a checker; it names no tests.
4. Its sorters, graph and symbols are reached through one outline door, so a page, a stylesheet and a script each keep their scan to themselves.

## Internal roles

1. The registration: its name, the suffixes it claims, the outline and stain dispatch, and the fields of the registry's contract.
2. The sorters: one per file kind, dispatching on the suffix, each reading its kind's structure, imports, selectors or exports.
3. The stainer: one walk the three readers share, each reading the kind its own suffix names.
4. The parser and formatter: one biome round trip, the switch that starts a kind's formatter for the gate, and the commit's own round trip with no switch.
5. The graph, symbols and checker: the page root, one file per unit, the edges the three kinds write, one DOM anchor read from all three kinds at once, a script's own methods and declarations, and biome's lint report under the same configuration.

## Invariants

1. The suffixes are one language: splitting a kind into a language of its own ends the three-way anchor index.
2. A page's root is the nearest ancestor serving an index page, read from the graph for both the up walk and the checker's unit.
3. Every tag the sorter pairs must close in the table it builds; a page that never closes an element owns the rest of the file.
4. A file is handed to biome under its own name, and a path its configuration excludes is said aloud, never counted as a pass.
