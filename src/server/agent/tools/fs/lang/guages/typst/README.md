# typst

Typst's own facts and toolchain: its line table, symbol index, module graph, pure-text parser, checker and stains.

## 1. Tool selection

1. Syntax checker → none
2. Semantic checker → the typst compiler
3. Test support → none

## 2. Design intent

1. A folder is the unit and no source directory is named: typst marks no project root, so a compilation is known by the folder it runs in.
2. The compiler is the judge, not this build: written files are compiled and the short diagnostics become the faults a report draws.
3. The rendered PDF is thrown away: a check never writes into the tree it reads.
4. The parser is a balance gate, not a compiler: it never runs typst and never resolves an import, so a draft naming a file not yet written still passes, and only an unclosed fence, inline raw or math span is refused.
5. A file is a graph unit and its top-level `#let` names are what it offers; its `#import` and `#include` lines are the edges out.

## 3. Known limits

1. A check compiles each file on its own and reads only the first error typst stops at, so a later error in the same file waits for the next pass.
2. An import that names a package or a URL lands nowhere a reader can follow.
3. typst must be on PATH; a project that keeps it elsewhere is not run.
