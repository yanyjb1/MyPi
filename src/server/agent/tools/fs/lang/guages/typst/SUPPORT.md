# External binaries

- syntax checker -> none (a pure-text balance gate)
- formatter -> typstyle
- semantic checker -> the typst compiler
- test support -> none

# Excluded support

1. A syntax gate that compiles
   - it is a balance gate, not a compiler: only an unclosed fence, inline raw or math span is refused.
2. A second error in one file
   - a check reads only the first error typst stops at, so a later one waits for the next pass.
3. An import naming a package or a URL
   - lands nowhere a reader can follow.
4. Tests
   - typst ships no test runner.
5. typst kept outside PATH
   - not run: the compiler must be on PATH.
