# cp — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

| file | holds |
|---|---|
| `mod.rs` | the language's registration: its name, markers, suffixes, table, symbols, graph facts, source flag, parser, formatter, checker and stainer |
| `outline.rs` | the structural scan and the line table: comments and literals blanked out, raw strings kept whole, brackets paired; declarations, comment runs, preprocessor lines, and the blocks inside a long body |
| `graph.rs` | the graph facts: the project domain, files as units, includes resolved through the compile database, and the database itself |
| `symbols.rs` | the symbol index: a type's members here and elsewhere, a namespace's declarations, a lone name's x-ray |
| `parse.rs` | the parser: one `clang` verdict on a text, kept against the file it was given for, and the one line it names when the text does not parse |
| `format.rs` | the formatter: `clang-format` under the project's own style file, and the text it refuses to set |
| `check.rs` | the checker: the translation unit a file belongs to, `clang-check`'s report, and how a missing program, database or command degrades |
| `highlight.rs` | the stainer: comments, preprocessor lines, raw and ordinary strings, numbers, keywords, calls and types over both halves of the language |

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser and its checker.
- Answers the registry's contract: the line table, the language's own shape, relations, graph facts,
  parser and checker.
- The graph facts feed the module graph; the narration is the machine's default.
- `graph.rs` holds the compile database read the parser and the checker share.
- `check.rs` holds the program lookup the parser shares.

## Must stay in step

1. A preprocessor line is blanked before braces are counted, and the compile database is read for its
   include directories alone: neither the table nor the graph ever trusts a macro body to balance.
2. The parser and the checker name the same standard and the same include directories, so a text the
   parser accepts is one the checker can read.
3. A unit is one file, so a header's own declarations are its own exports; nothing here aggregates a
   directory.

4. The table reads a function's body for its own blocks and for the types it holds: a call inside one
   is no declaration, and a macro standing above a signature lends it no bracket.

5. A checker that was handed no command has judged nothing, and says so: only a run that read the file
   can answer clean.
   directory.