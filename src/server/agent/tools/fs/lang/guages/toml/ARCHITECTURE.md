# toml — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

| file | holds |
|---|---|
| `mod.rs` | the language's registration: its name, one suffix, the sorter, the parser and the stainer; no marker, no graph, no symbol index, no checker, no tests, no formatter |
| `outline.rs` | the table scan and the line table: which line each header opens on, which line its last entry stands on, the name it carries, the multi-line strings it steps over, and one piece per table with its label `table` |
| `parse.rs` | the parser: one whole-document verdict from the `toml` crate, and the line its byte span falls on |
| `highlight.rs` | the stainer: comments, the four string forms with their multi-line bodies, numbers and dates, the literals and the document's own marks |

## Relations

- Registered in `lang`'s language list; no tool names it.
- Its parser runs in process, so it asks the shared process gate for nothing and holds no child of its own.
- Answers the registry's contract: the line table, this language's own shape, and a parser. No graph facts, no symbol index, no checker, no tests, no formatter.

## Must stay in step

1. `outline.rs` is the one place a table's two lines are decided: the table numbers pieces by it, and nothing else reads a header itself.
2. A header closes the table above it and opens its own; the leading keys are one piece of their own, whether a header follows them or not.
3. A blank line belongs to no table, so a table's piece ends on its last entry and never on the trailing gap that follows it.
4. A line inside a multi-line string is stepped over whole: it opens no table, and no entry stands there.