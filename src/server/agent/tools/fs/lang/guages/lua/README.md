# lua

A Lua script folds by keyword: each function is one piece, and stylua judges and sets the text while selene lints it.

## 1. Tool selection

1. Syntax checker → stylua
2. Semantic checker → selene
3. Test support → none

## 2. Design intent

1. A function is the unit a reader navigates by, so a script's pieces are its functions, named by what each binds; a non-function block draws no piece of its own unless it sits inside a long function, where its loops and branches become the key lines a reader jumps by.
2. Keyword pairing, not grammar: every function, if, for, while and repeat opens a block that its end or until closes, so the text is outlined without parsing it, and a block left open ends on its opening line.
3. Comments and strings are masked before any keyword is read, so a keyword buried in a comment or a string never opens or closes a block.
4. Formatting and parsing are one tool: a refusal stylua marks as a parse break is the only thing that stops a write, and its laid-out text is what a commit writes back.
5. Lint findings are warnings, not stops: only a finding selene calls an error reaches the report as one, since a linter must never halt a batch that only needs to hear it.

## 3. Known limits

1. A missing stylua or selene is no verdict against the text, so without the tools every script passes parse, format and check untouched.
2. A text stylua refuses without naming a parse break is read as a document that parses.
