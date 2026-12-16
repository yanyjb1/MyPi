# Profiles, Themes, Rules, and Skills Reference

## 1. Profiles (`profiles/<name>/`)

Create a directory under `<config_dir>/profiles/` or `<cwd>/.mypi/profiles/`. Nested directories such as `profiles/team/review/` register as `team.review` and can be selected before a session starts with `/profile team.review`.

Optional files inside a profile directory:

- `system.md`: overrides the system prompt.
- `compact.md`: overrides the compaction prompt (supports `{{focus}}`).
- `tools.yaml`: tool allowlist for this role:

```yaml
enabled:
  - read
  - grep
  - splice
  - write
  - todo
  - memo
```

- `config.yaml`: profile-scoped overrides (highest precedence layer).

Bridge tip: `mypi --bridge` defaults each adapter's profile to its adapter name when the front end does not specify one (for example `profiles/webui/`, `profiles/telegram/`, `profiles/weixin/`).

## 2. TUI Syntax Themes (`themes/<name>.json`)

Built-in themes shipped in `<config_dir>/themes/`: `titanium`, `tokyo-night`, `dracula`, `gruvbox`, `monokai`, `nord`, `cyberpunk`, `synthwave`.

Select by name or absolute path in `config.yaml`:

```yaml
config:
  ui:
    tui:
      theme:
        syntax: tokyo-night
```

Custom JSON palettes define 8 semantic slots: `comment`, `keyword`, `function`, `string`, `number`, `type`, `operator`, `punctuation`. Values accept `#rrggbb`, 256-color index, `vars` references, or `""` to reset to terminal default.

## 3. Browser Site Rules (`web-rules.json` + `web-rulesets/`)

Add regex match rules to extract main content and strip navigation/ads before passing Markdown to the model:

```json
{
  "match": "^docs\\.example\\.com/",
  "keep": [
    {
      "selector": "article.main-content",
      "drop": [".toc", ".edit-on-github"],
      "plaintify": false
    }
  ]
}
```

## 4. Custom Skills and Subagent Templates

- Custom skills: place `<config_dir>/skills/<name>/SKILL.md` (with optional `references/` and `scripts/`). Activate with `/skills <name>`, or enable `config.server.agent.skillAutoInjection: true` to advertise available skills automatically.
- Subagent templates: place `<config_dir>/agents/<name>.md` with YAML front matter listing `tools` and `{{var}}` placeholders in the body for the `task` tool.
