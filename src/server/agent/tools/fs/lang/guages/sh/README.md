# sh

The shell's own declarations, registered in `mod.rs`: its suffixes, line table, relation index, folder-rooted graph, parser, formatter, checker and stainer. One language covers `sh`, `bash` and `zsh`; a text's own first line says which dialect reads it.

## 1. Design / Schema

- Suffixes: `.sh`, `.bash`, `.zsh`, one language over all three. A suffix names no dialect, since most `.sh` files are bash in fact.
- Dialect: the interpreter the text's own shebang names, `env` and its flags stepped over; POSIX where a script claims none. A shell the shebang does not name is POSIX too.
- The unit is the folder a script sits in, named by its path from the repository root. A shell has no manifest, so nothing above the folder decides what belongs together.
- A unit's territory is every subfolder of it that holds a script outright. A shell declares no child inside a file, so a child points at no line.
- A unit's interface is the functions its scripts define, each as its own header reads.
- Edges: `source <path>` and `. <path>`, resolved against the script's own folder, and dropped when the path is computed at run time or lands outside the repository.
- A piece is a function. Its label is `<name> fn` and its exact is the header with the body's opener cut. A body with no brace is the one command after it, one line.
- Comment runs are key lines at their first and last line, as long as no code shares those lines. A run that owns nothing is a note to the reader and gets no number, except at the file's own head.
- A function at least 15 lines long hands out key lines of its own for the `if`, `case`, `for`, `while`, `until`, `select` and `{ }` blocks inside its body.
- Relations: one name, answered by the functions that bind it, in one script or across the workspace. At most 12 rows are listed per script.
- Parser: the text's own dialect under `-n`, read for its verdict alone. The text is handed down its stdin and what the shell parsed is thrown away.
- Formatter: `shfmt --language-dialect <dialect> -`.
- Checker: shellcheck, read as `json1`, in one pass per dialect the batch's scripts ask for. shellcheck reads no zsh, so a batch of zsh scripts is left unchecked.
- No tests: a shell has no test runner of its own.
- Stains: comments, single and double quotes, heredoc bodies, backtick and `$( )` substitutions, variables, keywords, calls, numbers, builtins and marks. A substitution or a variable inside a double quote keeps a span of its own, and a substitution's body is painted again as code, so the command it runs reads as one. A word after `if`, `while`, `until`, `then`, `do`, `else`, `elif` or `|` stands where a command does and paints as one; a word in a `case` body's pattern list does not.

### Relations output

A lone name prints its own declarations under one heading:

- `[x-ray] name` — where the name is defined, each row a path, a line, the function's own header and the lines it spans.

## 2. Design intent

- **One language, three dialects, and no chain of supersets.** The three agree on the structure this build reads, so one sorter serves them all; but each refuses scripts the others write, so the program that reads a text is the one its own shebang names.
- **A folder is a unit, and nothing claims a project.** A shell has no manifest to mark a project root, so the repository is the search domain and the folder is what a directory of scripts is known by. A directory holding a script outright is still a source tree of its own, so a sweep reaches it with no marker present.
- **A `source` is the only signpost.** A shell reaches another file through one line that names a path, and that path is resolved from where the script sits, not from where the workspace root is.
- **Structure lives behind the literals.** A shell's brackets appear in quotes, in `${…}`, in `$(( … ))` and in heredoc bodies as often as they appear as code, so one scan cuts every literal out and leaves its own width standing as blanks. The block pairing, the sorter and the stainer all read that one cut, and none of them reads a quote, a comment or a heredoc body as code.
- **A heredoc is owed from the line after its `<<`.** Its body is the one place where a `#` is text and an `if` is text, so the scan blanks it as a string and the stainer paints it as one.
- **A builtin is a command, not a keyword.** `echo`, `cd`, `printf` and their kin stand where a command stands; the reserved words are the ones that open and close a block.

## 3. Unresolved

- A start-up file such as `.bashrc` carries its own name where a suffix would stand, and a language is chosen by suffix alone, so such a file is claimed by no language of this build.
- A heredoc's body is painted as one string: the variables and substitutions that an unquoted delimiter would expand inside it are not read.
- A path built through a variable, a glob or a command substitution lands nowhere a reader can follow, so no edge is drawn for it.
- A function written inside a `$()` body is a piece of the file it sits in, and a query for its name answers there.
- `shfmt` is not on `PATH` until it is installed; without it a commit writes a shell file exactly as the model left it.

## 4. Config fields

None. The shell reads no key of its own; the toolchain is found beside this executable, then on `PATH`.