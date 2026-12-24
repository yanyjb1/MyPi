# Dependencies

- syntax checker -> serde_json (in process, no external binary)
- formatter -> none (a commit leaves the file as the model wrote it)
- semantic checker -> none
- test support -> none

# Excluded support

1. A document written on one line
   - one piece, so no container inside it can be named.
2. Two containers opened on one line
   - only the last is numbered by its key.
3. .jsonc and .json5
   - not claimed: both allow comments and trailing commas serde_json refuses.
