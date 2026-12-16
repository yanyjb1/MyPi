---
name: diy-mypi
description: Customize MyPi configuration, models, profiles, TUI themes, WebUI, bridge adapters, browser site rules, custom skills, or MyPi source code safely.
---

# diy-mypi

Use this skill when the user wants to configure, theme, extend, or customize MyPi. Most customizations take effect by editing plain text files without recompiling Rust.

## Guardrails

1. Always read the target file before editing. Never overwrite or drop existing `apiKey`, `baseUrl`, or user-defined providers.
2. Validate YAML and JSON syntax after editing. Malformed `models.yml` (or missing `contextWindow` / `maxOutputTokens`) causes MyPi to refuse to start.
3. For WebUI edits, keep 100% native HTML/CSS/JS with no build step, keep single files under 800 lines, and never add panel toggle buttons to `.panel-head` or `panel.css` (panels are injected into `#panel` by commands).

## Config Directory Resolution

- If `MYPI_CONFIG_DIR` is set, read and write only that directory.
- Linux: `~/.config/mypi/` (database at `~/.local/share/mypi/history.db`).
- Windows: `%APPDATA%\mypi\` (database at `%LOCALAPPDATA%\mypi\history.db`).

## References (Read Only What Matches the Request)

- Models, providers, dynamic headers, `config.yaml` precedence, and environment isolation: `references/models-and-config.md`
- Profiles, TUI syntax themes, browser site rules, custom skills, and subagent templates: `references/profiles-and-themes.md`
- WebUI hot customization, `adapters.yml`, external bot adapters, and source-level extension rules: `references/webui-and-adapters.md`

## Workflow

1. Identify which customization area the user asked for and read the matching reference file above.
2. Read the user's existing config or asset file in the resolved config directory.
3. Apply minimal, valid edits and report the exact file path and how to verify the change (restart TUI, refresh browser `F5`, or `/profile` / `/switch`).
