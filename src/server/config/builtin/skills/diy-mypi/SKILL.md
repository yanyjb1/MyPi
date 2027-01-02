---
name: diy-mypi
description: Customize MyPi config.yaml, models.yml, profiles, Orchestra (mypi conduct), WebUI hot edits, or HTTP bridge and adapters.yml safely.
---

# diy-mypi

Use this skill when the user wants to configure, theme, extend, or customize MyPi. Most customizations take effect by editing plain text files without recompiling Rust.

## Guardrails

1. Always read the target file before editing. Never overwrite or drop existing `apiKey`, `baseUrl`, or user-defined providers.
2. Validate YAML and JSON syntax after editing. Malformed `models.yml` (missing required fields) or unknown fields in `adapters.yml` cause startup refusal.
3. For WebUI hot edits, never create brand-new unbundled files inside `<config_dir>/webui/` (they return 404); keep 100% native HTML/CSS/JS under 800 lines per file and never add panel toggle buttons to `.panel-head` or `panel.css`.

## Config Directory Resolution

- If `MYPI_CONFIG_DIR` is set, read and write only that directory (project `.mypi/` is not overlaid).
- Linux / macOS: `~/.config/mypi/` (database at `~/.local/share/mypi/history.db`).
- Windows: `%APPDATA%\mypi\` (database at `%LOCALAPPDATA%\mypi\history.db`).

## References (Read Only the File Matching the Request)

1. `config.yaml` three-layer precedence and every key's memory/behavior impact and valid values: `references/config.md`
2. `models.yml` required/optional fields (`multiply`, `sampling`, `auto_compact`) and gateway `custom_headers` recipes: `references/models.md`
3. Profiles precedence, directory layout, `tools.yaml` allowlist, built-in tools/agents: `references/profiles.md`
4. Orchestra (`mypi conduct`) YAML syntax, judge protocol, and recommended companion config: `references/orchestra.md`
5. WebUI hot customization sweet spots, embedded file whitelist limits, and source extension rules: `references/webui.md`
6. HTTP/WS/SSE bridge protocol (5 frame kinds, route names) and `adapters.yml` schema: `references/bridge.md`

## Workflow

1. Identify which of the 6 areas matches the user's request and read only the corresponding reference file.
2. Read the user's existing config or asset file in the resolved config directory.
3. Apply minimal, valid edits and report the exact file path and verification step (restart TUI, refresh browser `F5`, or run `/profile` / `/switch`).
