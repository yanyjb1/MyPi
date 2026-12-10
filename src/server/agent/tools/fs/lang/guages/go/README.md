# go

Go's own facts and toolchain: its line table and kinds, its package graph, its relations and its parser, checker and tests.

## 1. Tool selection

1. Syntax checker → gofmt
2. Semantic checker → go build, go vet
3. Test support → go test

## 2. Design intent

1. A Go package is a directory and every file in it compiles together, so a unit is a directory and its own files are its text.
2. go vet says two different things on two streams — a compile failure and a reading complaint — and this language keeps that difference because a batch must hear which of the two it is.
3. A build of a main package would leave a binary beside the source, so the build target is thrown away: this tool never writes into the tree it reads.
4. Go has no module statement to point at, so a child package is declared by where it sits and carries no line of its own.

## 3. Known limits

1. A multi-module workspace is not read: one nearest module is the unit.
2. A group of imports is one piece, so a change inside it is answered by the group's first line.
3. A build tag or a file suffix that excludes a file from a package is not read; every file in a directory counts.
