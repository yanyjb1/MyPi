# typst — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its checker, and the shared verdict shapes for its answers.
3. It answers the registry's contract with a line table, its own shape, a symbol index, graph facts, a pure-text parser, a checker and stains; it declares no formatter or tests.
4. It names no source directory: any folder holding a typ file is a source tree of its own.
5. The graph facts feed the module graph, and the narration is this language's own.

## Internal roles

1. The registration: its name, its suffix, its sorter, symbol index, graph, source flag, parser, checker and stainer; no formatter or tests.
2. The sorter: headings and their reach, fenced blocks, script declarations and lists.
3. The symbol index and graph facts: a file as a unit, its `#import` and `#include` lines as edges, the top-level `#let` names it offers, and one name's declarations.
4. The parser: a pure-text balance gate over fences, inline raw and math spans, shielding comments and code strings, resolving no import.
5. The checker and the stainer: one compile per written file with its short diagnostics split into file, line, level and words, and the headings, comments, strings, math, directives and raw it paints.

## Invariants

1. The parser, the sorter and the stainer agree on what a fence is, so a body inside one is neither read as a directive nor painted as one.
2. The graph facts and the symbol index read one `#let` the same way, so every offered name is one the relation answers.
3. A diagnostic is matched to a write by the name the checker shows, so the checker and the batch name a file the same way.
