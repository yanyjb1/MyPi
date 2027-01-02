# Dependencies

- syntax checker -> built-in zero-dependency Protocol Buffers parser (in process, no external binary)
- formatter -> none
- semantic checker -> none
- test support -> none
- minimum supported version -> proto2 / proto3 / edition 2023

# Excluded support

1. Semantic validation of field numbers, imports, and type resolution
   - requires `protoc` or `buf` compiler toolchain and full import-path resolution.
2. Proto2 `group` fields with inline nested syntax edge cases
   - legacy proto2 feature deprecated in proto3 and edition 2023.
3. Custom option complex message literals spanning arbitrary extensions
   - rarely used and requires full protobuf descriptor parsing to validate accurately.
