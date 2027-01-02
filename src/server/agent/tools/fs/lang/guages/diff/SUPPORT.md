# Dependencies

- syntax checker -> none (read-only format; outlined and stained only)
- formatter -> none
- semantic checker -> none
- test support -> none
- minimum supported version -> unified diff / Git patch format

# Excluded support

1. Context diff (`***` / `---`) and normal ed-style diff formats
   - legacy formats rarely produced by modern Git or diff tooling.
2. Patch applicability and line-count checksum verification
   - requires target working-tree files and `patch` / `git apply` execution.
3. Binary patch payload decoding (`GIT binary patch`)
   - encoded binary data cannot be meaningfully outlined or syntax-highlighted.
