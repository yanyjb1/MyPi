# config architecture

## 1. Dependency boundaries

1. This domain reaches downward only to the platform for the environment and the native config root, and reads its own files; it never reaches up to the api, the storage schema, the agent loop, a front end, or `mcp`.
2. Consumers reach in for values and value types; they never open a config file themselves, and a key's origin stays this domain's private concern.
3. A key exists in exactly one declared place, so no reader, writer or template may carry a second copy of a name or default.

## 2. Internal roles

1. Key table — declares each setting's name, kind, default and comment, and renders the default file from that one declaration.
2. Loader — seeds the tree on a first start, then reads the layers once, handing out one whole-instance value and one per-directory view that resolves a key by merging layers and caching per directory and profile, keeping project scopes per folder so nothing caches "the current project"; every misparse becomes one warning shape.
3. Model area — parses the one global model file into providers and models and answers keyed lookups, prices and the default model.
4. Profile area — discovers profiles per directory, resolves duplicate and built-in names, and assembles the prompt, tool list and compaction of the active profile.
5. Built-in tree, source paths, themes and site rules — the compiled default files and where they land, the source layout, the palette resolution, and the site-rule manifest in force.

## 3. Flow of control

1. Startup seeds the tree first because the model file is one of the files it writes, reads the global model file, renders the template, then reads the layers.
2. A lookup takes a key and an optional profile, merges the layers at the process roots or one directory's roots, and returns the value or a warning.
3. The active profile is resolved for its directory before the session opens; the session then carries the name, and later lookups answer against the same roots.
