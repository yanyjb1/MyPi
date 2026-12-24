# External binaries

- syntax checker -> air format
- formatter -> air
- semantic checker -> lintr
- test support -> testthat

# Excluded support

1. A definition bound through assign or a computed name, and class-system members
   - not read: only a name left of an arrow is a definition, and class members are not pieces of their own.
2. A package-qualified call
   - not read, so a query naming a workspace package's function finds nothing.
3. The module graph
   - none: R declares no file-level import to follow, so there is no module view.
4. air or lintr before they are installed
   - a project without air is never parsed and one without lintr is never checked.
