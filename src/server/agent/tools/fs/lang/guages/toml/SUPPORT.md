# Dependencies

- syntax checker -> the toml crate (in process, no external binary)
- formatter -> none (a commit leaves the file as the model wrote it)
- semantic checker -> none
- test support -> none

# Excluded support

1. A multi-line array or string inside a table
   - not a piece of its own, and its continuation lines carry no number.
2. A table written entirely on one line
   - its header and its entry number on the same line.
