# lang — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

- `mod.rs` — module declarations and the registry's re-exports.
- `registry.rs` — the registry: the language contract, the language list, the suffix and name lookups, the rules a directory's source tree follows under a session's root and under the temp dir, and each directory's files as the session's loader enumerates them, the stains a language produces, the one constructor a memo of coordinates comes from, and the questions a tool asks.
- `graph/` — the module graph machine: units, edges, the upward importers walk, the builder that assembles a neighbourhood, and the view that prints it; it names no language.
- `table.rs` — one file's line table: stamps, paired lines, labels, the pieces a skeleton draws and the ones only a hit closes on, and the queries over them.
- `verdict.rs` — what a parser, a checker and a test run answer: whether a text parses, the line and column a parser names when it does not, and the verdicts.
- `guages/mod.rs` — declares the languages.
- `guages/rust/` — Rust's declaration and its own knowledge.
- `guages/python/` — Python's declaration and its own knowledge.
- `guages/notebook/` — the notebook's declaration and its own knowledge: the cell scan, one piece per cell, the ruff parser and checker, and no graph.
- `guages/web/` — the web's declaration and its own knowledge: one sorter per file kind, the page-rooted graph, the three-way anchor index, the biome parser and checker.
- `guages/markdown/` — Markdown's declaration and its own knowledge: the sorter, the fence staining that hands each body to the language it names, the reference scan, the note graph and the narration.
- `guages/cp/` — CP's declaration and its own knowledge: one domain for both halves, the file-per-unit graph, includes resolved through the compile database, and the clang parser and checker.
- `guages/go/` — Go's declaration and its own knowledge: one package per directory, the module-rooted graph, the brace-paired sorter, and the gofmt parser, the build and vet checker, and the test run.
- `guages/r/` — R's declaration and its own knowledge: the file's own level as pieces, a lone name's declarations, the air parser and the testthat run; no graph and no checker.
- `guages/json/` — JSON's declaration and its own knowledge: the bracket scan, one piece per container, and the `serde_json` parser; no graph, no checker, no formatter.
- `guages/toml/` — TOML's declaration and its own knowledge: the table scan, one piece per table, and the `toml` parser; no graph, no checker, no formatter.
- `guages/yaml/` — YAML's declaration and its own knowledge: the indentation scan, one piece per key and item, the `serde_yaml` parser, and the scalar bodies it steps over; no graph, no checker, no formatter.
- `guages/sh/` — the shell's declaration and its own knowledge: a dialect-aware sorter, the function index, a folder-rooted graph, the shfmt parser and formatter, and the shellcheck checker; no test runner.
- `guages/pwsh/` — PowerShell's declaration and its own knowledge: a brace-paired sorter over scripts, modules and manifests, the definition index, a folder-rooted graph over dot-sources and module imports, the language's own parser, the PSScriptAnalyzer formatter and checker, and the Pester run.
- `guages/ts/` — TypeScript's declaration and its own knowledge: a brace-paired sorter over pure `.ts` files, the member and namespace scan, the declaration index, a project-rooted graph over relative specifiers, the biome syntax gate and formatter, the project's own compiler and biome as two judges, and the node test run.
- `guages/xml/` — XML's declaration and its own knowledge: the tag scan, one piece per element, and the `quick-xml` parser; no graph, no checker, no formatter.

## Language layout

Every language directory keeps at most nine files: `mod.rs` (its declaration), `outline.rs` (the line table and any scan), `highlight.rs`, `parse.rs` (syntax check, never rewrites), `format.rs` (the commit-time formatter), `symbols.rs` (the symbol index), `graph.rs` (the module-graph facts and narration), `check.rs` and `test.rs`. A capability a language lacks is simply absent; a group over several file kinds (the web) folds its per-kind sorters into an `outline/` subfolder.

## Relations

- **`gate`**: the process machine a parser, a checker or a test run puts its child through; the language supplies the command line and reads the answer.
- **Nothing else in this crate but `summary`** through its consumers: a sorter answers text, never I/O.
- **Who calls it**: `read` (line numbers, budget, graph facts, source tree), `splice` (receipt anchors, the parser, the check), `edit`, `fault` (the check and the tests), `commit` (the formatter), `change`, `skeleton`, `grep` (its scan, its outline, its relation sections), `write` (the parser, the check).
- **Knows nothing about**: the workspace, the compiler's own vocabulary, any tool's caps or prose.

## Must stay in step

1. The opening and closing lines of a piece pair; a closing line names the line it closes. A tool that reads spans and a tool that reads reaches must agree on that pairing.
2. A label is the head's template with the names cut out; an exact is the head's own text. A tool that judges what a piece is reads the language's shape; a tool that asks where a name is declared reads the relation index. Neither cuts a label itself.
3. A new language is one knowledge file and one registry entry; nothing else in this crate learns its name or its suffixes.
4. A diagnostic reaches the write it belongs to by the name the checker gives that file, and by the line the checker reports; both must agree.
5. A file with no sorter numbers every line, so a new sorter narrows what a tool shows and never widens it.
6. A test's reach — its first attribute to its closing line — is derived for the test alone and never written back into the table, so no other reader sees it.
7. A sorter is handed the file's path with its text: a language covering several file kinds chooses its own grammar by the name, and a single-kind language ignores it.
8. A stainer produces spans in UTF-16 units, one line each; a consumer that paints must not recount a line's units on its own, and a language's stainer never consults another language's.
9. A fence's body is stained by the language its info string names, and Markdown is what asks: it reads the info string, cuts the body, calls that language and shifts its line numbers back into the whole document. The shared layer carries no fence knowledge, and two fences never consult each other.
10. A language's code runs and its stains agree: a language that names no run stains its whole text, so the constructor keeps every span; Markdown names its fences, so only a fenced line reaches a consumer.
11. A sorter's `veil` and a skeleton's `in_skeleton` agree: whatever a sorter veils stays a key line for `grep`, `splice` and `change`, and reaches no outline.