# External binaries

- syntax checker -> the text's own dialect (sh or busybox sh, bash, zsh) under -n
- formatter -> shfmt
- semantic checker -> shellcheck
- test support -> none

# Excluded support

1. A start-up file such as a shell rc
   - it carries its own name where a suffix would stand, so no language here claims it.
2. A heredoc body and a path built through a variable, glob or substitution
   - the body is painted as one string, and the built path lands nowhere a reader can follow.
3. Tests
   - a shell has no test runner of its own here.
4. shfmt before it is installed
   - not on PATH, so a commit writes the file exactly as the model left it.
