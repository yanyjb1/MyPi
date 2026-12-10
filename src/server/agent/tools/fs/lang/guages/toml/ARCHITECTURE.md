# toml — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.
3. It answers the registry's contract with a line table, its own shape and a parser; it declares no graph, symbol index, checker, tests or formatter.

## Internal roles

1. The registration: its name, its one suffix, its sorter, its parser and its stainer.
2. The sorter: one piece per table, the name it carries, the multi-line strings it steps over, and where each table opens and ends.
3. The stainer: comments, the string forms with their multi-line bodies, numbers, dates, literals and the document's own marks.

## Invariants

1. One scan decides a table's two lines: the table numbers pieces by it, and nothing else reads a header itself.
2. A header closes the table above it and opens its own, and the leading keys are one piece of their own.
3. A blank line belongs to no table, so a table's piece ends on its last entry, and a line inside a multi-line string is stepped over whole.
