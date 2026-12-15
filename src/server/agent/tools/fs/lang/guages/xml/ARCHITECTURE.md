# xml — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.

## Internal roles

1. The registration binds this language's facts to the shared contract; it declares no graph, symbol index, checker, tests or formatter.
2. The sorter turns one text into the line table the tools read, one piece per element.
3. The stainer turns one text into the spans a front end paints.

## Invariants

1. One scan decides an element's two lines: the table numbers pieces by it, and nothing else reads a tag itself.
2. The line count moves by the newlines of the run just stepped over, never by rescanning the text behind it, so a scan is one pass.
3. An element's anchor carries its id or name whenever it has one, so a copied header is the header the item mode answers.
