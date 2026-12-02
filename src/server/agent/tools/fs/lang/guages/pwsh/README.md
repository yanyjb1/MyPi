# pwsh

The PowerShell 7 language's own declarations: its suffixes, line table, relation index, folder-rooted graph, parser, formatter, checker, Pester tests and stainer. One language covers scripts, module bodies and manifests; a manifest answers the table and the toolchain but carries no code to run.

## 1. Design / Schema

- Suffixes: `.ps1` (script), `.psm1` (module body), `.psd1` (module manifest). All three share one sorter; a manifest is read for its shape and never executed.
- The unit is the folder a file sits in, named by its path from the repository root. A `.psd1` in a folder marks it as a module, but the folder is the unit either way.
- A unit's territory is every subfolder of it that holds one of its files outright. The language declares no child inside a file, so a child points at no line.
- A unit's interface is the functions, classes and enums its files define, each as its own header reads.
- Edges: a dot-source (`. <path>`), an `Import-Module`, and a `using module`, each resolved against the file's own folder and dropped when the path is computed at run time or lands outside the repository. A bare module name is looked up as `<name>.psm1`, `<name>.psd1`, or a `<name>/<name>.psm1` folder.
- A piece is a function, a filter, a workflow, a class or an enum. Its label is `<name> fn`, `<name> class` or `<name> enum`; its exact is the header with the body's opener cut. A body with no brace is the one line.
- Comment runs are key lines at their first and last line, as long as no code shares those lines. A run that owns nothing is a note to the reader and gets no number, except at the file's own head.
- A function at least 15 lines long hands out key lines of its own for the `if`, `elseif`, `else`, `foreach`, `for`, `while`, `do`, `switch`, `try`, `catch`, `finally`, `trap`, `begin`, `process` and `end` blocks inside its body.
- Relations: one name, answered by the functions, classes and enums that bind it, in one file or across the workspace. At most 12 rows are listed per file.
- Parser: the language's own `Parser::ParseInput`, the text handed down its stdin, read for its errors alone. What it built is thrown away.
- Formatter: PSScriptAnalyzer's `Invoke-Formatter`.
- Checker: PSScriptAnalyzer's `Invoke-ScriptAnalyzer`, one pass over the batch's scripts in a folder, its report read as errors and warnings.
- Tests: Pester `It` blocks, found by name and run filtered by their own names.
- Stains: comments, single and double quotes, here-string bodies, `$( … )` subexpression bodies, variables (`$name`, `$scope:name`, `${…}`), keywords, cmdlets, numbers, types and marks. A subexpression's body is painted again as code, so the statements it runs read as code.

### Relations output

A lone name prints its own declarations under one heading:

- `[x-ray] name` — where the name is defined, each row a path, a line, the piece's own header and the lines it spans.

## 2. Design intent

- **One language, three file kinds, no dialect.** Script, module body and manifest agree on the structure this build reads, so one sorter serves them all; a manifest simply carries no code to execute.
- **A folder is a unit, and a manifest marks a module.** PowerShell has no manifest that decides what belongs together, so the folder is what a directory of scripts is known by; a `.psd1` names it a module without changing that.
- **A dot-source and an import are the signposts.** A PowerShell file reaches another through one line that names a path or a module, and that is resolved from where the file sits.
- **Structure lives behind the literals.** A script's braces appear in quotes, in here-strings and in subexpressions as often as they appear as code, so one scan cuts every literal out and leaves its own width standing as blanks. The block pairing, the sorter and the stainer all read that one cut.
- **A function is a brace body.** Where the shell pairs a body with its closing word, PowerShell pairs a brace with its brace, so the sorter reads the physical braces and never a reserved word to know where a piece ends.

## 3. Unresolved

- A data section after `data { … }`, and a `#requires` statement, carry no piece of their own.
- A here-string's interpolated body is painted as one string: the variables and subexpressions an unquoted `@"…"@` would expand are not read inside it.
- A path built through a variable other than `$PSScriptRoot`, a wildcard or a command substitution lands nowhere a reader can follow, so no edge is drawn for it.
- `pwsh`, PSScriptAnalyzer and Pester are not on `PATH` until installed; without them a commit leaves the file as written and the check reports nothing.

## 4. Config fields

None. The language reads no key of its own; the toolchain is found beside this executable, then on `PATH`.
