# External binaries

- syntax checker -> pwsh (Parser::ParseInput)
- formatter -> pwsh
- semantic checker -> PSScriptAnalyzer
- test support -> Pester

# Excluded support

1. A data section or a requires statement
   - carries no piece of its own.
2. A here-string's interpolated body and a run-time path
   - the body is painted as one string, and a path built at run time lands nowhere a reader can follow.
3. pwsh, PSScriptAnalyzer and Pester before they are installed
   - not on PATH, so a commit leaves the file as written and the check reports nothing.
