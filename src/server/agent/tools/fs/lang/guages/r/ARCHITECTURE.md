# r — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

| file | holds |
|---|---|
| `mod.rs` | the language's registration: its name, suffixes, table, kinds, symbols, source flag, parser, formatter, checker, tests and stainer; no markers, no graph |
| `outline.rs` | the line table and the structural scan: the byte order mark dropped, comments and strings blanked, a backtick name kept as code, braces and parens paired per line; the file's own level, its bindings and calls, each piece's span and own text |
| `highlight.rs` | the stainer: comments, quotes and backtick names, numbers, keywords, calls and operators |
| `parse.rs` | the parser: one `air` verdict on a text, the line it names, the program lookup the checker and the tests share |
| `format.rs` | the formatter: `air` sets a text under the name it would have on disk, the text a commit writes back |
| `symbols.rs` | the symbol index: a lone name's declarations at the file's own level |
| `check.rs` | the checker: `lintr` over a project through `Rscript -`, one row per finding, an error a fault and the rest warnings |
| `test.rs` | the test support: the test file a change asks for, one `Rscript` run, its blocks counted and its failures placed |

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser, its checker and its test run.
- Answers the registry's contract: the line table, the language's own shape, relations, the parser, the checker and the tests.
- `parse.rs` holds the program lookup the checker and the test run share.
- It names no graph facts, so `read` shows no module view for its files and a directory of R files is no source tree of its own.

## Must stay in step

1. A piece's label ends in the kind `shape` answers to, and the name before it is what `relations` matches. One side reading a label the other does not write finds nothing.
2. The parser, the checker and the test run find their programs the same way: beside this executable, then on `PATH`, with the extension Windows keeps in a program's own name.
3. A derived test path is asked for once, however many spellings of the suffix reach the same file.
4. The driver's `LOADFAIL` line is the only word a project that will not load sends; `test.rs` reads it before it counts any block.
