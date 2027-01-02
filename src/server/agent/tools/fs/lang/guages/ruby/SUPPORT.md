# External binaries

- syntax checker -> `ruby -c -` (stdin)
- formatter -> `rubocop --autocorrect --stdin` (optional, skipped when `rubocop` is not on PATH)
- semantic checker -> `ruby -c <file>` + `rubocop` (optional, skipped when `rubocop` is not on PATH)
- test support -> none

# Excluded support

1. Module graph and symbol relations
   - Intentionally omitted (T2 tier): Ruby's dynamic metaprogramming (`define_method`, `method_missing`, Rails autoloading) cannot be reliably resolved statically.
