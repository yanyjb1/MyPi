# External Tooling

Syntax gate -> None (read-only format)
Formatter -> None
Semantic checker -> None
Test runner -> None
Minimum supported version -> Unified diff / Git patch format

# Excluded Support

1. Context diff (`***` / `---`) and normal ed-style diff formats
   - Legacy formats rarely produced by modern Git or diff tooling.
2. Patch applicability and line-count checksum verification
   - Requires target working-tree files and `patch` / `git apply` execution.
3. Binary patch payload decoding (`GIT binary patch`)
   - Encoded binary data cannot be meaningfully outlined or syntax-highlighted.
