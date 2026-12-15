# toml — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.

## Internal roles

1. The registration binds this language's facts to the shared contract; it declares no graph, symbol index, checker, tests or formatter.
2. The sorter turns one text into the line table the tools read, one piece per table.
3. The stainer turns one text into the spans a front end paints.

## Invariants

1. One scan decides a table's two lines: the table numbers pieces by it, and nothing else reads a header itself.
2. A header closes the table above it and opens its own, and the leading keys are one piece of their own.
3. A blank line belongs to no table, so a table's piece ends on its last entry, and a line inside a multi-line string is stepped over whole.
