# Dependencies

- syntax checker -> built-in zero-dependency Dockerfile validator (in process, no external binary)
- formatter -> none (a commit leaves the file as the model wrote it)
- semantic checker -> none
- test support -> none

# Excluded support

1. Shell syntax inside `RUN` bodies
   - `RUN` shell commands are not parsed by a shell interpreter; only Dockerfile structure, exec-form JSON arrays, and heredoc delimiters are checked.
