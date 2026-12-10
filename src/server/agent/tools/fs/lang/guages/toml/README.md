# toml

A TOML document: one piece per table, and the toml crate is the only judge of whether it reads.

## 1. Tool selection

1. Syntax checker → the toml crate
2. Semantic checker → none
3. Test support → none

## 2. Design intent

1. A table is what a model navigates by: a question about one is answered by its header's line, so numbering every key would bury the table under its own entries.
2. Not reformatted, ever: a general TOML formatter rewrites quoting and drops comments, so a commit leaves the file exactly as the model wrote it.
3. Duplicates are errors: the parser refuses a key written twice in one table, the most common hand-edit mistake.

## 3. Known limits

1. A multi-line array or string inside a table is not a piece of its own, and its continuation lines carry no number.
2. A table written entirely on one line numbers its header and its entry on the same line.
