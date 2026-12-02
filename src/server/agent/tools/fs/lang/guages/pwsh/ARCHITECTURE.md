# pwsh — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

- `mod.rs` — the language's registration: its name, suffixes, table, shape, symbol index, graph facts, source flag, parser, formatter, checker, Pester tests and stainer; no markers.
- `outline/` — the read of a text and the line table built on it. `scan.rs` cuts comments, block comments, strings, here-strings and subexpressions out with their own width left as blanks, recording every literal and every subexpression's own body; `sort.rs` pairs braces into spans and builds the table — the functions, classes and enums of a file, each piece's span and own text, the comment runs, and the control blocks inside a long function; `mod.rs` is what the rest of the crate reaches: the table, the shape, the suffix list, the read and the named.
- `graph.rs` — the graph facts: the folder as a unit, the subfolders it declares, the definitions a file exposes, the repository as a search domain, the directory a sweep finds loose, and the dot-source, `Import-Module` and `using module` edges.
- `symbols.rs` — the symbol index: one name's declarations, read from the table's function, class and enum pieces.
- `parse.rs` — the parser: one `Parser::ParseInput` verdict over stdin, remembered by content hash.
- `format.rs` — the formatter: the text as PSScriptAnalyzer's `Invoke-Formatter` sets it.
- `check.rs` — the checker: PSScriptAnalyzer's `Invoke-ScriptAnalyzer` over the folder's written scripts, its JSON report turned into faults, and the program lookup the parser, the formatter and the tests share.
- `test.rs` — the test support: the Pester `It` blocks a file declares on a line range, and the run that filters those names.
- `highlight.rs` — the stainer: the scan's literals plus the code left between them, read as comments, strings, variables, keywords, cmdlets, numbers, types, operators and punctuation; its word scan carries one head flag across lines, so a word where a command stands paints as a cmdlet.

## Relations

- Registered in `lang`'s language list; no tool or crate outside `pwsh` names it beyond the registry.
- Uses the shared process gate for its parser, its formatter, its checker and its tests.
- Answers the registry's contract: the line table, the language's own shape, symbols, the graph facts, the parser, the formatter, the checker and the stains.
- `check.rs` holds the program lookup `parse.rs`, `format.rs` and `test.rs` share.
- `highlight.rs` reads the scan's own output: the literals and code it recorded, and the subexpression bodies it hands back to be painted again.
- It declares no markers, so nothing claims a project root: the repository is its search domain, and a directory that holds one of its files outright is a source tree of its own.

## Must stay in step

1. A piece's label ends in the kind `shape` answers to, and the name before it is what `symbols` matches. One side reading a label the other does not write finds nothing.
2. The scan's literals and its code are the same width, line for line: the sorter pairs braces from the code alone and the stainer paints the literals at the columns the scan recorded. A scan that shifts one char breaks both.
3. A here-string's body is owed from the line after the `@"` or `@'` that opened it; the scan counts those lines and the stainer paints the body it blanked.
4. The suffixes share one sorter, so none of them changes a structure the table reads; a manifest is read for its shape and never run.
5. A checker's diagnostic reaches the write it belongs to by the name the checker gives that file; PSScriptAnalyzer names a file by the path it was handed.
