# Dependencies

- syntax checker -> serde_json for `.json`, built-in zero-dependency parser for `.jsonc` and `.json5` (in process, no external binary)
- formatter -> none (a commit leaves the file as the model wrote it)
- semantic checker -> none
- test support -> none

# Excluded support

1. A document written on one line
   - one piece, so no container inside it can be named.
2. Two containers opened on one line
   - only the last is numbered by its key.
