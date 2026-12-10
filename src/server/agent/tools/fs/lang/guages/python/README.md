# python

Python's own facts and toolchain: its line table, package graph, relations, parser, checker and tests.

## 1. Tool selection

1. Syntax checker → ruff format
2. Semantic checker → ty, ruff check
3. Test support → pytest

## 2. Design intent

1. Python declares nothing about which package holds it — the directory says it — so the graph reads directories.
2. Imports are read statically as written: a name reached through importlib, a local import or a fallback block is not followed, because the graph is a signpost, not a runtime.
3. A ruff finding is a warning, never an error, since a linter that called its own findings fatal would stop a batch that only needs to hear them.
4. Which relations live here, and how many members a row lists, are this language's own limits.

## 3. Known limits

1. A package list built by concatenation or a call falls back to the public-name rule, and a directory without an init file is not a package.
2. pytest must be on PATH; a project that keeps it in a virtual environment is not run.
