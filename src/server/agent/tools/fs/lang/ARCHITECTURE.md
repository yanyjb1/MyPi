# lang — architecture

## Dependency boundaries

- Every file tool talks to this registry for structure, and none names a language; a new language is one knowledge file and one registry entry.
- A language's module facts reach the disk only through the session's loader; the registry never reads a file itself.
- The module-graph machine and its default narration name no language, and no parser, checker or formatter is invoked here without a language supplying it.
- Nothing here knows a tool's caps or prose, the workspace, or the compiler's own vocabulary.

## Internal roles

- The registry: the language contract, the lookup by suffix and by name, the source-tree rules, the stains, and the one constructor a memo of coordinates comes from.
- The line table: one file's stamps, paired lines, labels, the pieces a skeleton draws and the ones only a hit closes on, and the queries over them.
- The verdict: what a parser, a checker and a test run answer.
- The module graph: units, edges, the upward importer walk, the builder that assembles a neighbourhood, and the view that prints it; a language alone decides whether an edge naming a part of a unit admits it.
- The language folders: one per language, each supplying its own facts and toolchain.

## Invariants

- A label is the head's template with the names cut out and an exact is the head's own text; neither a tool nor another language cuts a label itself.
- The opening and closing lines of a piece pair, so a tool that reads spans and a tool that reads reaches agree on the pairing.
- A stainer produces spans in UTF-16 units, one line each, and a language's stainer never consults another's.
- A file with no sorter numbers every line, so a new sorter narrows what a tool shows and never widens it.
- A language's code runs and its stains agree: one that names no run stains its whole text, while Markdown names only its fences.
