# lang — design

The language registry: one suffix names a language, and a language answers one line table per file and declares what else it can do. It builds no AST and knows no toolchain; every file tool asks it the same questions.

## 1. Design intent

- One language, one folder: every fact about a language lives in its own folder, and a tool asks the declarations rather than naming a language, a suffix or a toolchain.
- One answer, many readers: every tool reads the one line table, so structure stays consistent and line numbers never drift under an edit.
- Orthogonal capability slots: a language fills only what it can answer — table, symbols, graph, parser, formatter, checker, tests, stains — and an empty slot degrades gracefully instead of failing.
- Data and config languages declare less yet still carry a table: a document has no units to build, and a rewrite would destroy the comments and quoting the user wrote.
- Structure, not layout: a language is read for its structure alone; how a front end paints or where a tool writes is nobody's business here.

## 2. Known limits

- A language is chosen by suffix alone, so two languages sharing one suffix cannot be told apart.
- A parser reads one text, so a format whose structure is not its own text — a notebook — must translate its positions back.
- A heading's section is remembered by its heading line, and a diagnostic reaches a write only by the name its checker gives that file.
- A test's full path comes from the toolchain's own list, so a name two modules share runs in both.
