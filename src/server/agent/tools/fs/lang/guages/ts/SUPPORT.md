# External binaries

- syntax checker -> biome
- formatter -> biome
- semantic checker -> the project's own tsc, biome lint
- test support -> node test

# Excluded support

1. A path mapped through a tsconfig alias, and a bare package specifier
   - the alias target lands nowhere, and a package name is listed with no target.
2. A decorator, an overload signature and a type-parameter list
   - each carries no piece of its own.
3. An imported name used across files
   - not tracked: the relation index answers where a name is declared, not where it is used.
4. node, the project's typescript and biome before they are installed
   - a machine without them passes every text through the gate and the check reports nothing.
