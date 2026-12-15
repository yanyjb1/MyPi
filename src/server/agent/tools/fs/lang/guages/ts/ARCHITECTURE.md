# ts — architecture

## Dependency boundaries

1. It is registered in `lang`'s language list; no tool or crate outside it names it beyond the registry.
2. It uses the shared process gate for its syntax gate, formatter, checker and tests.
3. It claims only the pure TypeScript suffixes, so a React file is another language's affair and no sorter here reads it.

## Internal roles

1. The registration binds this language's facts and toolchain hooks to the shared contract; a capability it cannot answer stays empty.
2. The sorter turns one text into the line table the tools read.
3. The stainer turns one text into the spans a front end paints, in that text's own line coordinates.
4. The symbol index and the graph facts answer relations and module edges from this language's own reading.
5. The syntax gate, formatter, checker and tests drive the language's own toolchain and read its answers into the shared verdicts.

## Invariants

1. A piece's label ends in the kind shape answers to, and the name before it is what the symbol index matches.
2. The scan's literals and its code are the same width char for char, so the pairing and the painting never disagree.
3. A specifier is a piece only when its own statement carries it, and the graph joins the same statement and reads the same spelling.
4. A diagnostic reaches the write it belongs to by the name its judge gives that file, made relative to the project root by one function both judges use.
5. A file is read under the one biome configuration standing above it, and a path that configuration excludes is a refusal, never a pass.
