# ts

The TypeScript language: its line table, module graph, relations, syntax gate, formatter, two judges and tests. Only pure TypeScript is claimed; a React or JSX file belongs to no suffix here.

## 1. Tool selection

1. Syntax checker → biome
2. Semantic checker → the project's own tsc, biome lint
3. Test support → node test

## 2. Design intent

1. The syntax gate never needs node: it runs before every write, and biome is one binary that needs no runtime either, so a machine without node still stops a broken text.
2. The type check is the project's own: a project pins its compiler and configuration, and this language drives that compiler rather than carrying a copy, so a check reads the same types the build reads.
3. Two judges answer in different registers: a type error stops a commit and a lint finding does not, so neither reads the other's answer.
4. A missing judge is silent: without a compiler or a linter the report says only what was actually asked.
5. Structure lives behind the literals: one scan blanks every template and regular expression and leaves its width, so the pairing, sorter and stainer read the same cut.

## 3. Known limits

1. A path mapped through a tsconfig alias lands nowhere, and a specifier naming a package is listed with no target.
2. A decorator, an overload signature and a type-parameter list carry no piece of their own.
3. An imported name used across files is not tracked: the relation index answers where a name is declared, not where it is used.
4. node, the project's typescript and biome are not installed by this crate; without them the gate passes every text and the check reports nothing.
