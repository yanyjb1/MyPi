# sh

The shell's own facts and toolchain: one language over sh, bash and zsh, with a text's own first line saying which dialect reads it.

## 1. Tool selection

1. Syntax checker → the text's own dialect under -n
2. Semantic checker → shellcheck
3. Test support → none

## 2. Design intent

1. One language, three dialects, no chain of supersets: the three agree on the structure this build reads, so one sorter serves them all, but each refuses scripts the others write, so the program reading a text is the one its shebang names.
2. A folder is a unit and no directory is named for source: a shell has no manifest to mark a root, so the repository is the search domain and the folder is what a directory of scripts is known by.
3. A source line is the only signpost: a shell reaches another file through one line naming a path, resolved from where the script sits.
4. Structure lives behind the literals: one scan cuts every quote, substitution and heredoc out and leaves its width as blanks, and the block pairing, sorter and stainer all read that one cut.
5. A builtin is a command, not a keyword: reserved words open and close blocks, and the builtins stand where a command stands.

## 3. Known limits

1. A start-up file such as a shell rc carries its own name where a suffix would stand, so no language of this build claims it.
2. A heredoc's body is painted as one string, and a path built through a variable, a glob or a substitution lands nowhere a reader can follow.
3. shfmt is not on PATH until installed; without it a commit writes a shell file exactly as the model left it.
