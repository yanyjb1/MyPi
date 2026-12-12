# sql

A SQL script: each top-level statement is one piece, except the statements between a begin and its commit, which fold into one, and sqruff is the one judge that reads the text back, lays it out and lints it.

## 1. Tool selection

1. Syntax checker → sqruff
2. Semantic checker → sqruff lint
3. Test support → none

## 2. Design intent

1. A statement is the unit a model navigates by, so a script folds by statement, and a CREATE or ALTER object is the only piece a skeleton draws, by its kind and its name.
2. A transaction folds on one line: the statements between begin and its commit become a single piece, because a reader who jumps there wants the whole unit of work rather than each command inside it.
3. A dialect is the text's own: a header comment wins, then a project's sqruff configuration decides, and only with neither does a fixed default apply.
4. Lint findings are warnings, not stops: a linter that called its own findings fatal would halt a batch that only needs to hear them, and only a genuine parse break stops a write.

## 3. Known limits

1. A missing sqruff is no verdict against the text, so without the tool every script passes both parse and format untouched.
2. Only a parse break reported in sqruff's JSON stops a write; a refusal it states elsewhere is read as a document that parses.
3. With neither a dialect header nor a project configuration, one dialect is assumed, so another dialect's syntax may be judged by the wrong grammar.
