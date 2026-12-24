# External binaries

- syntax checker -> gofmt
- formatter -> gofmt
- semantic checker -> go build, go vet
- test support -> go test

# Excluded support

1. A multi-module workspace
   - not read: the nearest module is the unit, so a second module is outside what one check sees.
2. A change inside an import group
   - a group of imports is one piece, so the change is answered by the group's first line.
3. A build tag or a suffix that excludes a file from a package
   - not read: every file in a directory counts toward the package.
