# Dependencies

- syntax checker -> built-in zero-dependency Makefile validator (in process, no external binary)
- formatter -> none (a commit leaves the file as the model wrote it)
- semantic checker -> none
- test support -> none

# Excluded support

1. Shell syntax inside recipe bodies
   - Recipe commands are not parsed by a shell interpreter; only Make conditionals, `define`/`endef` blocks, and tab indentation of recipes are checked.
2. Autotools templates (`Makefile.am`, `Makefile.in`)
   - Not claimed to avoid false positives on template placeholders.
