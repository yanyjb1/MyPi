# sql — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser, formatter and checker reach sqruff through the shared process gate, and their answers carry the shared verdict shapes.
3. Its program lookup is its own, shared only between its parser, formatter and checker.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The parser, formatter and checker drive sqruff and read its answers into the shared verdicts.

## Invariants

1. One masked scan decides every piece's two lines, so a semicolon or keyword hidden inside a comment, a string or a dollar body never splits a statement.
2. The dialect is resolved once and the parser, formatter and checker all ask for it the same way, so none reads a text under a grammar another would not.
