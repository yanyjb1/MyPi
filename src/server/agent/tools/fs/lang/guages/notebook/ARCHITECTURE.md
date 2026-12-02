# notebook — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

| file | holds |
|---|---|
| `mod.rs` | the language's registration: its name, one suffix, the sorter, the parser, the formatter, the checker and the stainer; no marker, no graph, no symbol index, no tests |
| `outline.rs` | the line table and the cell scan: each cell's kind, the lines its brackets open and close on, and the file line every row of its source stands on; one piece per cell, its label its kind and its exact `cell N (kind)` |
| `parse.rs` | the parser: one `ruff` verdict on a text, and the cell and file line it names when the text does not parse |
| `format.rs` | the formatter: `ruff format` over stdin, the code cells set and the JSON and outputs kept |
| `check.rs` | the checker: the notebook's own directory as its unit, ruff's findings, and how a cell row becomes a file line |
| `highlight.rs` | the stainer: the document's own keys, strings, numbers and literals, since a notebook is one JSON text |

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser, its formatter and its checker, and the shared verdict shapes for their answers.
- Answers the registry's contract: the line table, this language's own shape, a parser, a formatter and a checker. No graph facts, no symbol index, no tests.
- Names no other language: the program lookup is its own copy, so no language learns another's name.

## Must stay in step

1. `outline.rs` is the one place a cell's lines are decided: the table numbers pieces by it, and the parser and the checker turn ruff's cell rows into file lines by it, so all three agree on where a cell starts and which line each of its rows stands on.
2. A cell counts from 1 both here and in ruff's report; a change to that counting breaks the checker's placement and the item headers at once.
3. The parser and the checker name a cell the same way, `cell N (kind)`, so a model reading one can find the other.
