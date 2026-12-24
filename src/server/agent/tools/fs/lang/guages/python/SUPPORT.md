# External binaries

- syntax checker -> ruff format
- formatter -> ruff
- semantic checker -> ty, ruff check
- test support -> pytest

# Excluded support

1. A package list built by concatenation or a call
   - falls back to the public-name rule, and a directory without an init file is not a package.
2. pytest kept in a virtual environment
   - not run: pytest must be on PATH, so a project that keeps it elsewhere is not found.
