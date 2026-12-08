# ts

The TypeScript language's own declarations: its suffixes, line table, relation index, module graph, syntax gate, formatter, two judges and tests. Only pure TypeScript is claimed — a React or JSX file belongs to no suffix here.

## 1. Design / Schema

- Suffixes: `.ts`, `.mts`, `.cts`. A `.d.ts` falls into `.ts` and is read as an ordinary file. `.tsx` is claimed by nothing, so a React file is read by no sorter of this language.
- A project is a directory holding `package.json` or `tsconfig.json`; the nearest one above a file is that file's project. `packages` is claimed as a source directory, so a workspace's own packages are trees under it.
- The unit is one file: a module, named by its path from the project root.
- A unit's territory is the modules its own text imports and that exist on disk.
- A unit's interface is every declaration it exports, as its own header reads.
- Edges: a specifier beginning with `.` is resolved against the file's own directory, trying the path itself, then each suffix, then an `index` file of each suffix. A specifier naming a package lands nowhere: it is another project's file, and the graph never leaves this one. A line that re-exports is marked as such. `require(…)` and `import(…)` count wherever a statement carries them.
- A piece is a function, a class, an interface, a type alias, an enum, a namespace, a member of a class or an interface body, or a binding that holds a function. A specifier (`import`, `export … from`, `export *`, `export { … }`) is a piece too. A label is `<name> <kind>` and an exact is the header with the body's opener cut.
- A piece ends where its own statement does, never on the declaration written below it: a specifier whose module stands lines below and a type alias written as a union each stay one piece, and a binding keeps every line of its value.
- Comment runs are key lines at their first and last line, as long as no code shares those lines. A run that owns nothing gets no number, except at the file's own head.
- A function or a method at least 15 lines long hands out key lines of its own for the braces inside its body.
- Relations: one name, answered by the functions, classes, interfaces, types, enums, namespaces and members that bind it. At most 12 rows are listed per file.
- Parser: biome's own formatter on the text, read for its refusal alone. The one configuration standing above the file is the only one read, and a path that configuration excludes is a refusal rather than a pass.
- Formatter: biome's own formatter, under that same configuration.
- Checker: two judges. The project's own `node_modules/typescript` reports type errors as errors; biome lints the batch's files as warnings, with each path named as that configuration names it, and a path it excludes is reported rather than passed over. A judge that is not installed is not asked.
- Tests: `it`, `test` and `specify` blocks, found by name and run by the node runtime that owns them.
- Stains: comments, strings, templates, regular expressions, keywords, type names, called names, numbers, operators and punctuation.

### Relations output

A lone name prints its own declarations under one heading:

- `[x-ray] name` — where the name is declared, each row a path, a line, the piece's own header and the lines it spans.

## 2. Design intent

- **The syntax gate never needs node.** A gate runs before every write, so it is the most frequent call of the four tools. biome is one binary that needs no runtime either, so a machine without node still stops a broken text instead of letting it through.
- **The type check is the project's own.** A project pins its compiler and its configuration in `node_modules`; the language drives that compiler rather than carrying a copy of its own, so a check reads the same types the project's build reads.
- **Two judges answer in different registers.** A type error stops a commit and a lint finding does not, so the type check fills the error slot and the linter the warning slot. Neither reads the other's answer.
- **A missing judge is silent.** Without a compiler the type check simply has no opinion, and without a linter the warnings are empty; a report says only what was actually asked.
- **Structure lives behind the literals.** A template literal holds braces, and a regular expression holds brackets; one scan blanks every literal and leaves its width standing, so the block pairing, the sorter and the stainer all read the same cut.

## 3. Unresolved

- A path the compiler maps through a `paths` alias in `tsconfig.json` lands nowhere: the graph reads no configuration, so an alias import is drawn as written and resolved against the file's own directory.
- A specifier that names a package is listed with no target, and a package's own files are never read.
- A decorator, an overload signature and a type parameter list carry no piece of their own.
- An imported name used across files is not tracked: the relation index answers where a name is *declared*, not where it is used.
- `node`, a project's `typescript` and `biome` are not installed by this crate; without them the gate passes every text, and the check reports nothing.

## 4. Config fields

None. The language reads no key of its own; `node` and `biome` are found beside this executable, then on `PATH`, and the compiler is read from the project's own `node_modules`.