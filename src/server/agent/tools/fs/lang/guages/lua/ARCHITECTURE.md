# lua — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser, formatter and checker reach stylua and selene through the shared process gate, and their answers carry the shared verdict shapes.
3. Its program lookup is its own, shared only between its parser, formatter and checker.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The parser, formatter and checker drive stylua and selene and read their answers into the shared verdicts.

## Invariants

1. One masked scan decides every block's two lines, so a keyword hidden inside a comment or a string never opens or closes a block.
2. The parser and the formatter drive stylua the same way, so the text the formatter sets is the text the parser judges parsed.
