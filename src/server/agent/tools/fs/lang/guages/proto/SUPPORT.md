# External Tooling

Syntax gate -> Built-in pure-Rust parser (zero external binary, zero extra crate)
Formatter -> None
Semantic checker -> None
Test runner -> None
Minimum supported version -> proto2 / proto3 / edition 2023

# Excluded Support

1. Semantic validation of field numbers, imports, and type resolution
   - Requires `protoc` or `buf` compiler toolchain and full import-path resolution.
2. Proto2 `group` fields with inline nested syntax edge cases
   - Legacy proto2 feature deprecated in proto3 and edition 2023.
3. Custom option complex message literals spanning arbitrary extensions
   - Rarely used and requires full protobuf descriptor parsing to validate accurately.
