# ts — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool or crate outside it names it beyond the registry.
2. It uses the shared process gate for its syntax gate, formatter, checker and tests.
3. It answers the registry's contract with a line table, its own shape, symbols, graph facts, a gate, a formatter, a checker and stains.
4. It claims only the pure TypeScript suffixes, so a React file is another language's affair and no sorter here reads it.

## Internal roles

1. The registration: its name, source directories, suffixes, table, shape, symbol index, graph facts, source flag, syntax gate, formatter, checker, tests and stainer.
2. The sorter: one scan that cuts comments, strings, templates and regular expressions out and pairs braces into spans, building a file's declarations, members, namespaces and long-body blocks.
3. The graph facts and symbol index: the project root, the file as a unit, the modules it imports, and one name's declarations.
4. The syntax gate, formatter and checker: one biome round trip under the one configuration standing above the file, the text biome sets, and the compiler and linter answers.
5. The tests: the test heads a file declares, the run that filters them, and the reader that turns the runtime's report into faults.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what the symbol index matches.
2. The scan's literals and its code are the same width char for char, so the pairing and the painting never disagree.
3. A specifier is a piece only when its own statement carries it, and the graph joins the same statement and reads the same spelling.
4. A diagnostic reaches the write it belongs to by the name its judge gives that file, made relative to the project root by one function both judges use.
5. A file is read under the one biome configuration standing above it, and a path that configuration excludes is a refusal, never a pass.
