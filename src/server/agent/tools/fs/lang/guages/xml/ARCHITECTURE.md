# xml — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.
3. It answers the registry's contract with a line table, its own shape and a parser; it declares no graph, symbol index, checker, tests or formatter.

## Internal roles

1. The registration: its name, its one suffix, its sorter, its parser and its stainer.
2. The sorter: where each element opens and closes, the anchor it answers to, how comments, CDATA and declarations are stepped over, and one piece per element.
3. The stainer: comments, CDATA bodies, declarations, tag and attribute names, quoted values and entities.

## Invariants

1. One scan decides an element's two lines: the table numbers pieces by it, and nothing else reads a tag itself.
2. The line count moves by the newlines of the run just stepped over, never by rescanning the text behind it, so a scan is one pass.
3. An element's anchor carries its id or name whenever it has one, so a copied header is the header the item mode answers.
