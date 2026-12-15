# yaml — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. Its parser runs in process, so it asks the shared process gate for nothing and holds no child.

## Internal roles

1. The registration binds this language's facts to the shared contract; it declares no graph, symbol index, checker, tests or formatter.
2. The sorter turns one text into the line table the tools read, one piece per key or item.
3. The stainer turns one text into the spans a front end paints.

## Invariants

1. One scan decides a line's indentation and reach: the table numbers pieces by it, and nothing else measures indentation itself.
2. A scalar's body is measured from its marker line's depth, so a sibling at that depth ends it and starts a piece of its own.
3. A line inside a scalar is stepped over whole: it carries no number and nothing after it is read from it.
