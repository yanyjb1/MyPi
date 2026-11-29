# sh — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

1. `mod.rs` — the language's registration: its name, suffixes, table, shape, symbol index, graph facts, source flag, parser, formatter, checker and stainer; no markers, no tests.
2. `outline.rs` — the one read of a text: comments, quotes, substitutions and heredoc bodies cut out with their own width left as blanks, every literal recorded with its ink, and the words that open and close a block paired into spans; and the line table built on it: the functions of a file, each piece's span and own text, the comment runs, and the blocks inside a long function.
3. `graph.rs` — the graph facts: the folder as a unit, the subfolders it declares, the functions a script exposes, the repository as a search domain, the directory a sweep finds loose, and the `source` edges.
4. `symbols.rs` — the symbol index: one name's declarations, read from the table's function pieces.
5. `parse.rs` — the parser: one `bash -n`, `sh -n` or `zsh -n` verdict on a text, remembered by shell and content hash.
6. `format.rs` — the formatter: the text as `shfmt` sets it, under the dialect the file's suffix names.
7. `check.rs` — the checker: shellcheck over the folder's written scripts, one pass per dialect, its JSON report turned into faults, and the program lookup the parser and formatter share.
8. `highlight.rs` — the stainer: the scan's literals plus the code left between them, read as comments, strings, variables, keywords, calls, numbers, builtins, operators and punctuation.

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser, its formatter and its checker.
- Answers the registry's contract: the line table, the language's own shape, symbols, the graph facts, the parser, the formatter, the checker and the stains.
- `check.rs` holds the program lookup `parse.rs` and `format.rs` share.
- `highlight.rs` reads `outline.rs`'s own output and never parses the text a second time.
- It declares no markers, so nothing claims a project root: the repository is its search domain, and a directory that holds a script outright is a source tree of its own.

## Must stay in step

1. A piece's label ends in the kind `shape` answers to, and the name before it is what `symbols` matches. One side reading a label the other does not write finds nothing.
2. The scan's literals and its code are the same width, line for line: the sorter pairs blocks from the code alone and the stainer paints the literals at the columns the scan recorded. A scan that shifts one char breaks both.
3. A heredoc's body is owed from the line after the `<<` that named it, in the order the redirections were written; the sorter and the stainer both rely on that line count.
4. The parser, the formatter and the checker read the dialect from the same suffix: `sh` is POSIX, `bash` is a superset, `zsh` has no tool that reads it.
5. A checker's diagnostic reaches the write it belongs to by the name the checker gives that file; shellcheck names a file by the path it was handed.