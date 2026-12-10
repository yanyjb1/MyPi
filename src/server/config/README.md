# config

This domain owns every configuration source and the values read from them: the layered `config.yaml`, the single global `models.yml`, and the `profiles/` folders. It owns no front end, database, agent loop or browser tool; consumers ask it for values, and it never renders or holds conversation state.

## 1. Design

### Sources and layers

1. Configuration — `config.yaml`, layered as profile overlay over the project `.mypi` over the global root over the built-in default.
2. Model — one `models.yml` in the global root only, written once on the first start that finds none and never again.
3. Profile — `profiles/<name>/`, layered as the project `.mypi` over the global root.

A key is resolved per key: the highest layer holding a valid value wins, an unparseable or unknown value warns and the next layer is tried, and a key no layer has takes the built-in default. Only warnings are surfaced; a missing key is silent, and a bad value never stops the program.

### Roots and profiles

The global root is the platform's own config directory, unless `MYPI_CONFIG_DIR` replaces both roots with one directory and disables the project and global search. The project layer counts only when the startup directory carries `.mypi`, so nothing this tool writes or reads scatters beside a project's own files.

A profile is looked up for the directory a session stands in, never a parent: the pick happens before a session opens, so a later `cd` moves only what the next session may open with. A profile is a directory whose dotted relative path is its name, carrying an optional prompt, tool list, compaction instruction and full configuration overlay; the session chooses the active profile rather than a key.

### Bootstrap

The built-in tree mirrors the global root's shape and is compiled in: a start writes every file the root misses without overwriting anything, a file the user already holds elsewhere is left whole, and a failed write stops the start, because a root half seeded is a root nobody can reason about. The rendered `config.yaml` is the one file not drawn from the tree.

### Site rules

The site-rule manifest names a rule in place or another file of rules resolved beside it, flattened into one ordered list; the browser domain is its only reader, asking for the regions, drops and plain-text lists a page keeps. A root without a readable manifest falls back to the compiled one, and a set that fails costs only that set.

## 2. Design intent

1. Three sources, one reader each: a value's origin decides who may edit it.
2. A key's name carries its head, so `config.` and `models.` never share a namespace.
3. A bad value is reported and replaced by the next valid layer, so configuration is never fatal.
4. Profiles are presentation and behaviour, not process state; the session carries which profile it uses.
5. Disk stays the source of truth: both files are read once at startup and the process runs on that one instance for its whole life.

## 3. Deliberate non-goals and known limits

1. Skills are deferred; the reader will mirror profiles as directory, name and description.
2. `mcp` is not a configuration source here.
