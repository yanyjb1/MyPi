# config

This domain owns every configuration source and the values read from them: the layered `config.yaml`, the single global `models.yml` and the `profiles/` folders. It owns no front end, database, agent loop or browser tool; consumers ask it for values, and it never renders or holds conversation state.

## 1. Sources and layers

1. Configuration — one `config.yaml`, layered as the project `.mypi` over the global root over the built-in default, with the active profile's overlay applied on top.
2. Model — one `models.yml` in the global root only, written once on the first start that finds none and never again.
3. Profile — a `profiles/` directory present in both the project `.mypi` and the global root.

A key is resolved per key: the highest layer holding a valid value wins, an unparseable or unknown value warns and the next layer is tried, and a key no layer has takes the built-in default. Only warnings are surfaced; a missing key is silent, and a bad value never stops the program.

## 2. Roots and profiles

The global root is the platform's own config directory, unless `MYPI_CONFIG_DIR` replaces both roots with one directory and disables the project and global search. The project layer counts only when the startup directory carries `.mypi`, so nothing this tool reads or writes scatters beside a project's own files.

A profile is matched to the directory a session stands in, never a parent, because the pick happens before a session opens. A profile is a directory whose dotted relative path names it and may carry a prompt, a tool list, a compaction instruction and a full configuration overlay; the session carries which profile it uses rather than a key.

## 3. Bootstrap

The built-in tree mirrors the global root's shape and is compiled in. A start writes every file the root misses without overwriting anything, leaves a file the user already holds whole, and stops on a failed write, because a root half seeded is a root nobody can reason about. The rendered `config.yaml` is the one file not drawn from that tree.

## 4. Site rules

The browser domain is the only reader of the site-rule manifest, which names rules in place or in files resolved beside it and flattens them into one ordered list of regions, drops and plain-text spans. A root without a readable manifest falls back to the compiled one, and one failing set costs only that set.

## 5. Design intent

1. Three sources, one reader each: a value's origin decides who may edit it.
2. A bad value is reported and replaced by the next valid layer, so configuration is never fatal.
3. Profiles carry presentation and behaviour, not process state.
4. Disk stays the source of truth: both files are read once at startup and the process runs on that one instance for its whole life.

## 6. Deliberate non-goals and known limits

1. Skills are not read as a configuration source here.
2. `mcp` is not a configuration source here.
