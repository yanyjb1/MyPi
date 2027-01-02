# External binaries

- syntax checker -> `zig ast-check --color off` (stdin)
- formatter -> `zig fmt --stdin`
- semantic checker -> `zig ast-check --color off <file>`
- test support -> `zig test --color off <file> --test-filter <name>`

# Excluded support

1. `.zon` manifest files (`build.zig.zon`)
   - Not claimed as Zig source units; only read for project title discovery.
2. Package imports defined solely in `build.zig`
   - Relative `@import("foo.zig")` edges resolve to landing files; named package imports stay visible as external edges.
