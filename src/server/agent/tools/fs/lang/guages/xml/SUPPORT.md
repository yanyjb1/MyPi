# Dependencies

- syntax checker -> quick-xml (in process, no external binary)
- formatter -> none (a commit leaves the file as the model wrote it)
- semantic checker -> none
- test support -> none

# Excluded support

1. An attribute's quoting and a document's single root
   - unchecked.
2. A tag, its content and its end on one line
   - one piece, so a nested element sharing that line cannot be named separately.
3. Namespaces
   - read as part of the tag's text rather than split off.
