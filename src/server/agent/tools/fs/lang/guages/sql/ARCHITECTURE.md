# sql — architecture

## Dependency boundaries

1. It is registered in the language list; no tool names it.
2. Its parser, formatter and checker reach sqruff through the shared process gate, and their answers carry the shared verdict shapes.
3. It answers the registry's contract with a line table, its own shape, a parser, a formatter and a checker; it declares no graph, symbol index or tests.
4. The program lookup is its own copy, shared only between its parser, formatter and checker; it names no other language.

## Internal roles

1. The sorter: each statement's two lines, the begin-to-commit block folded into one piece, and the CREATE or ALTER object drawn with its kind and name.
2. The parser: sqruff lint asked for parse errors alone, and only the Unparsable section of its report read as the gate a write must pass.
3. The formatter: sqruff fix, whose laid-out text a commit writes back as it stands.
4. The checker: sqruff lint's findings turned into the warnings a report draws, never a stop.
5. The stainer: keywords, comments, the several string and name quotes, numbers and parameters.

## Invariants

1. One masked scan decides every piece's two lines, so a semicolon or keyword hidden inside a comment, a string or a dollar body never splits a statement.
2. The dialect is resolved once and the parser, formatter and checker all ask for it the same way, so none reads a text under a grammar another would not.
