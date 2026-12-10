# yaml — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.
3. It answers the registry's contract with a line table, its own shape and a parser; it declares no graph, symbol index, checker, tests or formatter.

## Internal roles

1. The registration: its name, its two suffixes, its sorter, its parser and its stainer.
2. The sorter: how a line reads, what a key opens below it, how far a nested or scalar body reaches, and one piece per key or item.
3. The stainer: comments, quotes and block scalar bodies, literals, anchors and the document's own marks.

## Invariants

1. One scan decides a line's indentation and reach: the table numbers pieces by it, and nothing else measures indentation itself.
2. A scalar's body is measured from its marker line's depth, so a sibling at that depth ends it and starts a piece of its own.
3. A line inside a scalar is stepped over whole: it carries no number and nothing after it is read from it.
