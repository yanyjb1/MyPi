# External binaries

- syntax checker -> biome
- formatter -> biome
- semantic checker -> biome lint
- test support -> none

# Excluded support

1. A same-directory import as an importer
   - the upward walk reads whole directories, never the files beside the one viewed.
2. A style or script block inside a page
   - it is one piece of its page, never a file of its own.
3. A selector anchored only by an attribute, and a run-time path
   - the attribute-only selector is not matched and a path built at run time is not followed.
4. biome kept in a local package tree
   - not found: biome must be on PATH.
5. Tests
   - the web suffixes have no runner of their own here.
