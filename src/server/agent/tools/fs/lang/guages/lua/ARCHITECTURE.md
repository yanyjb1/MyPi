# lua — architecture

## Dependency boundaries

1. It is registered in the language list; no tool names it.
2. Its parser and formatter reach stylua, and its checker reaches selene, all through the shared process gate, and their answers carry the shared verdict shapes.
3. It answers the registry's contract with a line table, its own shape, a parser, a formatter and a checker; it declares no graph, symbol index or tests.
4. The program lookup is its own copy, shared only between its parser, formatter and checker; it names no other language.

## Internal roles

1. The sorter: comments and strings masked, the keyword blocks paired across lines, each function drawn as a piece with the name it binds, and a long function's own loops and branches handed out as key lines.
2. The parser: stylua asked to lay the text out, a parse break it names read as the fault a write must pass, and a missing tool read as a document that parses.
3. The formatter: stylua's laid-out text, which a commit writes back as it stands.
4. The checker: selene's findings turned into faults and warnings, a finding it calls an error a fault and every other a warning, neither a stop.
5. The stainer: keywords, comments, strings, numbers, call names and type initials.

## Invariants

1. One masked scan decides every block's two lines, so a keyword hidden inside a comment or a string never opens or closes a block.
2. The parser and the formatter drive stylua the same way, so the text the formatter sets is the text the parser judges parsed.
