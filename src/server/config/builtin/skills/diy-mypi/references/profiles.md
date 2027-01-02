# Profiles and Tool Allowlist Reference

## Precedence and Discovery

Profiles resolve highest to lowest (higher priority shadows lower priority):

1. Project local: `<cwd>/.mypi/profiles/` (skipped when `MYPI_CONFIG_DIR` is set)
2. Global config dir: `<config_dir>/profiles/`
3. Built-in profiles: `default`, `chat`, `webui`

Discovery rules:
- Any directory containing `system.md` is registered as a profile.
- Nested directories join path components with `.` (for example `profiles/team/review/system.md` -> `team.review`, selected via `/profile team.review`).
- Duplicate profile names inside the same root mark that name unusable.
- In `mypi --bridge`, `post/init` without an explicit `profile` defaults to the calling adapter's name (e.g. `webui`, `telegram`, `weixin`) and automatically falls back to `default` if no such profile exists.

## Files Inside `profiles/<name>/`

- `system.md` (required): overrides the system prompt.
- `compact.md` (optional): overrides compaction prompt (supports `{{focus}}`). Takes precedence over `config.server.request.compact.instructionFile`, which in turn overrides built-in `default/compact.md`.
- `tools.yaml` (optional): allowlist of enabled tools; omitted or malformed falls back to all tools.

Example `tools.yaml`:

```yaml
enabled:
  - read
  - grep
  - splice
  - write
  - todo
  - memo
```

Rule: if both `edit` and `splice` appear in `enabled`, `edit` is automatically dropped with a warning.

## All 19 Built-in Tool Names

`read`, `grep`, `splice`, `edit`, `write`, `cd`, `alias`, `shell`, `kairos`, `mcp`, `task`, `final`, `browser`, `search`, `fetch`, `todo`, `memo`, `skill`, `context`.

## Built-in Subagent Templates and Skills

- Subagent templates live in `<config_dir>/agents/<name>.md` (built-in: `explore`, `review`, `verify`, `worker`), using YAML front matter for `tools` and `{{var}}` placeholders in the body.
- Custom skills live in `<config_dir>/skills/<name>/SKILL.md` with optional `references/` and `scripts/` (built-in: `diy-mypi`, `scholar-research`, `search-sources`).
