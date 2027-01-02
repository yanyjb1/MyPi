# External binaries

- syntax checker -> serde_json (in process) + ruff (when on PATH)
- formatter -> ruff
- semantic checker -> ruff check
- test support -> none

# Excluded support

1. A notebook whose JSON is laid out on one line
   - one piece holding the whole file.
2. A raw cell whose bytes are not UTF-8
   - reported against the notebook rather than the cell.
3. ruff kept in a virtual environment
   - not run: ruff must be on PATH.
