# json — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.

## Internal roles

1. The registration binds this language's facts to the shared contract; it declares no graph, symbol index, checker, tests or formatter.
2. The sorter turns one text into the line table the tools read, one piece per container.
3. The stainer turns one text into the spans a front end paints.

## Invariants

1. One scan decides a container's two lines: the table numbers pieces by it, and nothing else reads a bracket itself.
2. The scanner and the parser agree by construction: a document whose brackets do not pair yields no pieces, which is exactly what the parser refuses.
