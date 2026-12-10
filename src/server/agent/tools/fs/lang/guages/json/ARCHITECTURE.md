# json — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.
3. It answers the registry's contract with a line table, its own shape and a parser; it declares no graph, symbol index, checker, tests or formatter.

## Internal roles

1. The registration: its name, its one suffix, its sorter, its parser and its stainer.
2. The sorter: one piece per container, the key it answers to, and where each container opens and closes.
3. The stainer: quoted strings, numbers, literals and the document's own marks; a document has no comments.

## Invariants

1. One scan decides a container's two lines: the table numbers pieces by it, and nothing else reads a bracket itself.
2. The scanner and the parser agree by construction: a document whose brackets do not pair yields no pieces, which is exactly what the parser refuses.
