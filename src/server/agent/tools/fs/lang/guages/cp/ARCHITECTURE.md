# cp — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool names it.
2. It uses the shared process gate for its parser and its checker.
3. It answers the registry's contract with a line table, its own shape, relations, graph facts, a parser, a formatter and a checker.
4. The graph facts feed the module graph, and the narration is the machine's default.

## Internal roles

1. The registration: its name, the source directories it names, suffixes, table, symbols, graph facts, source flag, parser, formatter, checker and stainer.
2. The sorter: comments and literals blanked, raw strings kept whole, brackets paired, and the declarations, comment runs, preprocessor lines and blocks of a long body.
3. The graph facts: the project domain, files as units, includes resolved through the compile database, and the database itself.
4. The symbol index: a type's members here and elsewhere, a namespace's declarations, and a lone name's x-ray.
5. The parser, formatter and checker: one clang verdict kept against its file, clang-format under the project style, and clang-check over a unit.

## Invariants

1. A preprocessor line is blanked before braces are counted and the database is read for include directories alone, so neither the table nor the graph trusts a macro body to balance.
2. The parser and the checker name the same standard and the same include directories, so a text the parser accepts is one the checker can read.
3. A unit is one file, so a header's own declarations are its own exports and nothing here aggregates a directory.
4. A checker handed no command has judged nothing and says so: only a run that read the file can answer clean.
