# rust

Rust's own facts and toolchain: its line table, graph facts, relations, parser, checker and tests.

## 1. Tool selection

1. Syntax checker → rustfmt
2. Semantic checker → cargo check
3. Test support → cargo test

## 2. Design intent

1. Rust knows what an impl block is, so the relation limits live here, not in the tool.
2. A parser, checker and test run are the language's own; the shared side only schedules them.
3. The graph facts speak files while the machine above speaks units.

## 3. Known limits

1. A macro-generated item is not seen; only the text is read.
2. A test whose full path the toolchain does not list cannot be run by name.
