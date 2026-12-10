# r

R's own facts and toolchain: its line table, relation index, parser, checker and tests.

## 1. Tool selection

1. Syntax checker → air format
2. Semantic checker → lintr
3. Test support → testthat

## 2. Design intent

1. A definition is a binding, not a keyword: a name sits left of an arrow and the kind right of it, so the sorter reads both sides instead of a head word.
2. R's file system spelling is upper case, and lower case reaches the same file on a case-folding disk, so both suffixes are claimed and one test path is asked for once.
3. A test file and the source it tests are separate files by convention, so the test a change asks for is derived from the source's name rather than found inside it.
4. A package is loaded before its tests run, because testthat alone cannot see a project's functions and a test that cannot call them fails for the wrong reason.

## 3. Known limits

1. A definition bound through assign or a computed name is not read, and class-system members are not pieces of their own.
2. A package-qualified call is not read, so a query naming a workspace package's function finds nothing.
3. air and lintr are not on PATH until installed; a project without air is never parsed and one without lintr is never checked.
