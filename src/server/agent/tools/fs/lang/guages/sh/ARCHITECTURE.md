# sh — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

1. `mod.rs` — the language's registration: its name, suffixes, table, shape, symbol index, graph facts, source flag, parser, formatter, checker and stainer; no markers, no tests.
2. `outline/` — the read of a text and the line table built on it. `scan.rs` cuts comments, quotes, substitutions and heredoc bodies out with their own width left as blanks, recording every literal and every command substitution's own body; `sort.rs` pairs the words that open and close a block into spans and builds the table — the functions of a file, each piece's span and own text, the comment runs, and the blocks inside a long function; `mod.rs` is what the rest of the crate reaches: the table, the shape, the suffix list, the dialect and the read.
3. `graph.rs` — the graph facts: the folder as a unit, the subfolders it declares, the functions a script exposes, the repository as a search domain, the directory a sweep finds loose, and the `source` edges.
4. `symbols.rs` — the symbol index: one name's declarations, read from the table's function pieces.
5. `parse.rs` — the parser: one `-n` verdict from the text's own dialect, remembered by content hash.
6. `format.rs` — the formatter: the text as `shfmt` sets it, under its own dialect.
7. `check.rs` — the checker: shellcheck over the folder's written scripts, one pass per dialect they ask for, its JSON report turned into faults, and the program lookup the parser and formatter share.
8. `highlight.rs` — the stainer: the scan's literals plus the code left between them, read as comments, strings, variables, keywords, calls, numbers, builtins, operators and punctuation; its word scan carries one `Mood` across lines, so a word after a reserved word or a pipeline paints as a command and a `case` pattern does not.

## Relations

- Registered in `lang`'s language list; no tool or crate outside `sh` names it beyond the registry.
- Uses the shared process gate for its parser, its formatter and its checker.
- Answers the registry's contract: the line table, the language's own shape, symbols, the graph facts, the parser, the formatter, the checker and the stains.
- `check.rs` holds the program lookup `parse.rs` and `format.rs` share.
- `highlight.rs` reads the scan's own output: the literals and code it recorded, and the command bodies it hands back to be painted again.
- It declares no markers, so nothing claims a project root: the repository is its search domain, and a directory that holds a script outright is a source tree of its own.

## Must stay in step

1. A piece's label ends in the kind `shape` answers to, and the name before it is what `symbols` matches. One side reading a label the other does not write finds nothing.
2. The scan's literals and its code are the same width, line for line: the sorter pairs blocks from the code alone and the stainer paints the literals at the columns the scan recorded. A scan that shifts one char breaks both.
3. A heredoc's body is owed from the line after the `<<` that named it, in the order the redirections were written; the sorter and the stainer both rely on that line count.
4. The dialect `outline::dialect` reads off a text's first line names the program the parser, the formatter and the checker hand it to; the three suffixes share one sorter, so none of them changes a structure the table reads.
5. A checker's diagnostic reaches the write it belongs to by the name the checker gives that file; shellcheck names a file by the path it was handed.