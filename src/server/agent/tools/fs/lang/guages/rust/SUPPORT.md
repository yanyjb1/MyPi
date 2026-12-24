# External binaries

- syntax checker -> rustfmt
- formatter -> rustfmt
- semantic checker -> cargo check
- test support -> cargo test
- minimum supported edition -> 2015

# Excluded support

1. A macro-generated item
   - not seen: only the source text is read, so an item a macro expands is not a piece of its own.
2. A test whose full path the toolchain does not list
   - it cannot be run by name, because only the compiler's own listed names are asked for.
