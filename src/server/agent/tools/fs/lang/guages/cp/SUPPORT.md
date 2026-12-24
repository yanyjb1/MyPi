# External binaries

- syntax checker -> clang
- formatter -> clang-format
- semantic checker -> clang-check
- test support -> none

# Excluded support

1. A macro that expands to a declaration
   - not seen: only the source text is read.
2. An include reached only through a system path, a generated header or a missing build directory
   - lands nowhere, because the build database is what names what can be known.
3. A syntax error below a header the parser was never given
   - the reading ends on the spot, so the error goes unreported and clang-check is the second opinion.
4. Tests
   - C and C++ carry none of their own here.
