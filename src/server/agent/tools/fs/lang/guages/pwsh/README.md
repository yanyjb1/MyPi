# pwsh

The PowerShell 7 language: its line table and kinds, its folder graph, its relations, its parser, formatter, checker, Pester tests and stainer. One language covers scripts, module bodies and manifests; a manifest answers the table and the toolchain but carries no code to run.

## 1. Tool selection

1. Syntax checker → pwsh Parser::ParseInput
2. Semantic checker → PSScriptAnalyzer Invoke-ScriptAnalyzer
3. Test support → Pester

## 2. Design intent

1. One language, three file kinds, no dialect: script, module body and manifest agree on the structure this build reads, so one sorter serves them all.
2. A folder is a unit and a manifest marks a module: a directory of scripts is known by its folder, and a manifest names it a module without changing that.
3. A dot-source and an import are the signposts: a file reaches another through one line naming a path or a module, resolved from where the file sits.
4. Structure lives behind the literals: one scan cuts every quote, here-string and subexpression out and leaves its width as blanks, and the block pairing, sorter and stainer all read that one cut.
5. A function is a brace body: PowerShell pairs a brace with its brace, so the sorter reads physical braces and never a reserved word to find a piece's end.

## 3. Known limits

1. A data section or a requires statement carries no piece of its own.
2. A here-string's interpolated body is painted as one string, and a path built at run time lands nowhere a reader can follow.
3. pwsh, PSScriptAnalyzer and Pester are not on PATH until installed; without them a commit leaves the file as written and the check reports nothing.
