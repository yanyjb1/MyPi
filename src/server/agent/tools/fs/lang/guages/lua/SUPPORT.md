# External binaries

- syntax checker -> stylua
- formatter -> stylua
- semantic checker -> selene
- test support -> none

# Excluded support

1. A missing stylua or selene
   - no verdict against the text: without the tools every script passes parse, format and check untouched.
2. A text stylua refuses without naming a parse break
   - read as a document that parses.
