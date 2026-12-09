# config architecture

## Files

1. `mod.rs` — module declarations and re-exports only.
2. `builtin.rs` — the built-in tree: seeding a root from it, one compiled file by path, the profile names it carries.
3. `builtin/` — the tree itself, in the global root's shape: `models.yml`, `adapters.yml`, `profiles/<name>/`, `themes/`, `web-rules.json` and `web-rulesets/`.
4. `registry/` — `types` (kinds, defaults, values, `Key`), `macros` (the `keys!` macro), and `table` (lookup, predicates, key helpers, `template`).
5. `schema.rs` — the one `keys!` invocation: every `config.*` and `models.*` key with kind, default and comment.
6. `load/` — `types` (`Config`, `Inner`, `Layers`, `Effective`, `BrowserOptions`), `entry` (the one read), `api` (default model, profiles, writes), `source` (layer reading, the seed, the `config.yaml` template), `effective` (per-key merge), `check` (merged-value checks).
7. `model/` — `types` (providers, models, prices, currency), `protocol` (`ProtocolId` and its error), `effort`, `parse` (the file and providers), `entry` (one model), `query` (keyed lookup).
8. `profile/` — `types` (`ResolvedProfile`, `DEFAULT_PROFILE`, `builtin`), `discover` (scan, precedence, duplicate names, the names on offer), `resolve` (prompts, tools, compaction).
9. `paths.rs` — `ConfigPaths`: the project's `.mypi` and the global root, the files and folders under them, and `project_dir`.
10. `notice.rs` — `ConfigNotice` and the shared warning constructor.
11. `rules.rs` — the site-rule manifest, the sets it names, their flattening, and the compiled answer (feature `browser`).
12. `write.rs` — textual `write_key` for `config.yaml`.
13. `themes.rs` — the palette folder's name, the default's name, and a name resolved to a file.

## Public surface

- `Config::load`: the whole configuration, read once at startup.
- `Config::get(key, profile)` and `Config::get_json(key, profile)`: one value, where an unknown key is an error.
- `Config::effective(profile)`: all `config.*` values for one profile at the process's roots.
- `Config::effective_in(cwd, profile)`: the same at one directory's roots.
- `Config::models`, `model_by_id`, `default_model(profile, cwd)`, `resolve_key(provider)`.
- `Config::resolve_profile(name, cwd)`, `Config::profiles(cwd)`, `Config::notices(profile)`, `Config::set_default_model(id)`.
- `Config::paths`.
- `Value`, `ConfigNotice`, `ResolvedProfile`.
- `ModelsConfig`, `Provider`, `ModelEntry`, `Cost`, `Currency`, `ResolvedModel`.
- `ProtocolId`, `ProtocolError`, `Effort`: the `api` and `effort` values of `models.yml`.
- `paths::ConfigPaths`.
- `KEY_*` constants from `schema.rs`, and `registry::{lookup, template, model_key, provider_key}`.
- `builtin::{install, read, profiles}`: seed a root from the tree, one compiled file by its path inside it, the profile names it carries.
- `load::source::{seed, template}`: the two halves of a start, the tree and the rendered `config.yaml`.
- `themes::{DEFAULT, THEMES_SUBDIR, locate}`: the palette name the key falls back to, the folder the files land in, and a name resolved to a file.
- `rules::load(paths, notices)` for the site rules in force; `rules::{Rule, Part}` carry no fields to their readers, since `Rules::regions`, `Part::selector` and `Part::drops` are the whole surface.

## Relationships

- **Who calls config**: the api (`Call::Config`, default model, pools), the agent register (`resolve_profile`, models, default model), and the browser tools, which receive `BrowserOptions`, `Rules` and the bring-to-front switch as values.
- **One directory's roots**: a profile is resolved for the directory a session stands in, so `effective_in`, `resolve_profile`, `profiles` and `default_model` take a `cwd`; the project layer and its profile list are read once per project folder and kept, and nothing caches "the current project".
- **Who config calls**: `platform::env` for the environment and the global config root, whose `config_dir()` must answer the platform's native directory (`%APPDATA%\mypi` on Windows), `platform::os` indirectly through it, and `ipc::endpoint` for the endpoint kind.
- **What it does not know**: the api, storage's schema, any front end, `mcp`; it reads three sources and hands out values.

## Must stay in step

1. `schema.rs` and `registry::template()`, because a key exists in exactly one place and the template is rendered from the table.
2. The file names in `paths.rs` and the names the tree spells: a profile's folder holds `system.md` and `compact.md`, and the root holds `config.yaml`, `models.yml` and `adapters.yml`.
3. The key path `config.server.api.defaultModel` in `write.rs` and the schema entry.
4. `builtin/profiles/` and `profile::builtin`: a profile name is a folder in the tree, and the folder is the only place that name is listed.
5. The README's key table and `schema.rs`.
6. `Provider.protocol` and `ProtocolId`, because the file spells the protocol as text and the parsed provider carries the value.
7. `builtin/themes/` and `themes::DEFAULT` plus the schema key's default: a palette shipped without a name the key can spell is a file nobody starts on.

## Not wired yet

1. External call sites still use the old typed `cfg.app.*`, `McpConfig` and no-argument `default_model`, and they move when their own domains are refactored.
2. Skills are not read here yet.