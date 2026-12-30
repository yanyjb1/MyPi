# MyPi DIY Guide

One of MyPi's design goals is to be easy to take apart and tweak: most customization needs no Rust recompilation at all — just edit plain YAML, Markdown, JSON, CSS, or JS under `~/.config/mypi/`. You can also run `/skills diy-mypi` inside MyPi and let the agent help you edit config, themes, or WebUI files. This guide lists every entry point by module.

---

## 1. Three-Layer Config Precedence and Isolation

`config.yaml` is merged key by key from highest to lowest priority (an invalid key only emits a warning and falls back to the next layer instead of aborting startup):

1. Project local: `<project>/.mypi/config.yaml` (startup directory only; never walks parent directories)
2. Global config dir: `~/.config/mypi/config.yaml` (`%APPDATA%\mypi\config.yaml` on Windows)
3. Built-in defaults (defined in `src/server/config/schema.rs`)

To run a completely isolated sandbox (e.g., testing a new model or benchmarking without touching daily config or history):

```bash
MYPI_CONFIG_DIR=/tmp/mypi-exp XDG_DATA_HOME=/tmp/mypi-exp-data mypi
```

---

## 2. Custom Profiles: Prompts, Tool Allowlist, and Compaction Style

Create a folder under `~/.config/mypi/profiles/` or `<project>/.mypi/profiles/` to register a profile (nested folders map with dots, e.g., `profiles/team/review/` becomes `team.review`). Switch before a session starts with `/profile <name>` in the TUI.

A profile folder can contain up to 3 optional files:

- `system.md`: overrides the system prompt.
- `compact.md`: overrides the compaction instruction (supports the `{{focus}}` placeholder).
- `tools.yaml`: restricts the tools this profile may call, e.g., a writing-only or shell-free coding assistant:

```yaml
enabled:
  - read
  - grep
  - splice
  - write
  - todo
  - memo
```

Tip: when `mypi --bridge` creates a session without an explicit profile, the bridge defaults `profile` to the adapter name. You can give `webui`, `telegram`, and `weixin` their own `profiles/<adapter>/system.md` so each frontend gets a tailored tone and toolset.

---

## 3. Customizing `models.yml`: Dynamic Headers, Retry Statuses, and Subagent Routing

Beyond `baseUrl` and `apiKey`, `models.yml` supports several useful extension fields:

```yaml
providers:
  custom:
    baseUrl: https://your-gateway.example/v1
    protocol: openai-completion
    apiKey: ${MY_GATEWAY_KEY}
    authHeader: true
    retry_statuses: [400, 403, 502, 503]
    custom_headers:
      - X-Session-Id: "{{uuid4_session}}"
      - X-Compact-Epoch: "{{uuid_compact}}"
      - X-Req-Trace: "mypi-{{random8_request}}"
      - User-Agent: ""
    models:
      - id: my-reasoner
        name: My Reasoner
        contextWindow: 200000
        maxOutputTokens: 16384
        vision: true
        subagent: true
        reasoningEfforts: [low, medium, high]
        currency: USD
        cost:
          input: 3.0
          output: 15.0
          cacheRead: 0.3
          cacheWrite: 3.75
```

- `custom_headers`: applied in order; an empty string `""` drops a built-in or protocol header of the same name (`User-Agent`, `Accept`, etc.). Supports 6 reserved words, either bare (`uuid4_session`) or inside `{{...}}`:
  - `uuid_<scale>`: 32 lowercase hex digits (no hyphens)
  - `uuid4_<scale>`: standard 36-char hyphenated lowercase UUID v4
  - `random<N>_<scale>`: 1 to 64 decimal digits
  - `hex<N>_<scale>`: 1 to 64 lowercase hex digits
  - `timestamp_<scale>`: Unix epoch seconds
  - `timestamp_ms_<scale>`: Unix epoch milliseconds
- 4 lifetime scales `<scale>`:
  - `session`: fixed for the whole session; regenerated when the model changes
  - `compact`: fixed within one context window; regenerated after compaction
  - `request`: fixed for one conversation round; kept across retries of that round
  - `onetime`: freshly generated for every HTTP attempt
- `subagent: true`: allows the `task` tool to dispatch this model to subagents.
- `reasoningEfforts`: enables `/effort <rung>` in the TUI and effort pills in the WebUI.

### 3.1 Common Gateway `custom_headers` Recipes

Copy and trim as needed for the provider you are connecting to:

OpenRouter (app attribution on the dashboard):

```yaml
custom_headers:
  - HTTP-Referer: "https://github.com/your-org/your-app"
  - X-Title: "mypi"
```

OpenCode Go / Zen (session prompt-cache affinity):

```yaml
custom_headers:
  - x-opencode-session: "{{uuid4_session}}"
  - User-Agent: "mypi"
```

Anthropic / Claude Code compatible proxies (session attribution + per-attempt request ID):

```yaml
custom_headers:
  - X-Claude-Code-Session-Id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

OpenAI / Codex compatible proxies (session affinity + per-attempt request ID):

```yaml
custom_headers:
  - session-id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

Generic gateways (Bifrost, LiteLLM, LLMGateway, etc.):

```yaml
custom_headers:
  - x-session-id: "{{uuid4_session}}"
  - x-request-id: "{{uuid4_onetime}}"
```

Distributed tracing and timestamps (W3C `traceparent` + replay-protection millisecond timestamp):

```yaml
custom_headers:
  - traceparent: "00-{{uuid_request}}-{{hex16_onetime}}-01"
  - X-Request-Timestamp: "{{timestamp_ms_onetime}}"
```

Drop or override built-in default headers (defaults are `User-Agent: mypi/<version>` and `Accept: application/json`):

```yaml
custom_headers:
  - User-Agent: ""
  - Accept: ""
```

---

## 4. Zero-Build Hot-Editing for the WebUI

On first startup, `mypi --bridge` extracts the embedded WebUI to `~/.config/mypi/webui/` and serves those files from disk on every request. Edit and hit `F5`:

1. Colors and typography: edit `~/.config/mypi/webui/styles/02-tokens.css` to tweak light/dark CSS variables (`--accent`, fonts, reading width, syntax colors).
2. Global keybindings: edit `~/.config/mypi/webui/keymaps.json` (defaults: `Ctrl+Alt+O` folds all tool cards, `Ctrl+Alt+Y` folds all reasoning blocks).
3. Stream and component logic: every file is under 800 lines with no bundler; edit the native ES modules under `js/` directly.
4. Right-drawer panel plugins: see `src/ui/bridge/adapter/web/panels/` (`citation`, `hub`, `memo`, `usage`, `webpage`). Register `{ id, label, css, template(), load(session), fill(node, session) }` via `PanelRegistry`; panels are mounted into `#panel` by commands, without touching `.panel-head` or `panel.css`.

---

## 5. TUI Visual and Interaction Preferences

### 5.1 Syntax Highlighting Themes

8 built-in JSON palettes live in `~/.config/mypi/themes/`: `titanium`, `tokyo-night`, `dracula`, `gruvbox`, `monokai`, `nord`, `cyberpunk`, `synthwave`.

Select by name or absolute path in `config.yaml`:

```yaml
config:
  ui:
    tui:
      theme:
        syntax: tokyo-night
```

A custom theme only needs 8 semantic slots (supports `#rrggbb`, 256-color indices, `vars` references, or `""` to reset to terminal default): `comment`, `keyword`, `function`, `string`, `number`, `type`, `operator`, `punctuation`.

### 5.2 Rewind Safety, Scrolling, and Billing Display

```yaml
config:
  server:
    pruneOnRewind: false
    agent:
      loop:
        autoPrepare: true
    platform:
      timezone: UTC+8
  ui:
    lang: en
    tui:
      fx:
        currency: CNY
        usdCny: 6.0
      zone:
        tree:
          cherishYourWords: true
        main:
          history:
            focusLine: 3
            scrollHeight: 5
            cardFoldBudget: 10
            todoFold: 8
```

- `cherishYourWords: true`: swaps `Enter` and `Shift+Enter` in `/tree` to prevent accidental rewinds.
- `pruneOnRewind: false` (default): forks a new branch on rewind instead of pruning in place, usable with `/tree` and the WebUI `< x / y >` switcher.

---

## 6. Writing Your Own Adapter in ~100 Lines

`mypi --bridge` exposes a unified HTTP/SSE/WebSocket protocol (full spec in `src/ui/bridge/API.md`). Any language that can send HTTP POST can connect. The `adapters/` directory ships 3 zero-heavy-dependency examples:

- `adapters/telegram/`: pure Python stdlib Telegram bot with image/document downloads, single-user pairing, and `host/attach` keep-alive.
- `adapters/weixin/`: pure Python stdlib WeChat bot with QR login and encrypted media handling.
- `adapters/supervisor/`: pure Python stdlib multi-agent supervisor CLI (`list`/`ask`/`wait`/`read`/`interrupt`) for driving another MyPi session.

Register your adapter in `~/.config/mypi/adapters.yml` so `mypi --bridge` manages its lifecycle:

```yaml
port: 8737

adapters:
  webui:
    forbid: [post/delete]
  my-bot:
    local-only: true
    thinking: false
    tools: false
    chunk: 4000
    forbid: [post/delete, post/default_model]
    command: "python3 /path/to/my_bot/app.py"
```

---

## 7. Browser Site Rules and Skills

### 7.1 Browser Site Rules (`web-rules.json` + `web-rulesets/`)

MyPi ships 32 built-in site rulesets under `~/.config/mypi/web-rulesets/`. To extract clean content from an internal docs site or blog, add a regex rule to keep the article body and drop sidebars/ads:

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

### 7.2 Custom Skills and Subagent Templates

- Skills: place `~/.config/mypi/skills/<name>/SKILL.md` (with optional `references/` and `scripts/`). With `config.server.agent.skillAutoInjection: true`, the first message of a new session lists available skills; they can also be invoked by name in the TUI.
- Subagent templates: place under `~/.config/mypi/agents/` with a YAML front matter `tools` list and `{{var}}` placeholders in the body, dispatched by the `task` tool.

---

## 8. Source-Level Development

If you modify Rust code directly, follow three project conventions:

1. Respect the one-way dependency matrix in `tests/architecture.rs`; declare new edges in `ALLOWED` and run `cargo test` to verify.
2. When adding a language under `src/server/agent/tools/fs/lang/guages/`, implement orthogonal capability slots (outline, highlight, dry-run parse, format, static check, targeted test, module graph) incrementally.
3. Keep files concise (<= 800 lines, ideally <= 500), keep `mod.rs` limited to declarations and re-exports, and use single-line English `//` comments.

---

## 9. Core Design Notes

### 9.1 Minimal Dependencies and Active Memory Return

- No tokio runtime is used. On startup the server caps glibc arenas at 2 (`M_ARENA_MAX = 2`) and calls `malloc_trim(0)` after releasing large request bodies, flushing tool results, or sending large IPC frames.
- On the TUI side, the history zone uses monotonic slot IDs, a lazy rendered-product layer, and bounded eviction (`cacheMargin`, `overscan`), keeping memory proportional to the viewport rather than total transcript length.
- Relevant keys:
  - `config.ui.tui.zone.main.history.cacheMargin` (default `64`)
  - `config.ui.tui.zone.main.history.overscan` (default `12`)
  - `config.ui.tui.zone.main.history.cardFoldBudget` (default `10`)

### 9.2 The FS Quartet and 18-Language Support

- MyPi replaces blind whole-file overwrites with four coordinated tools: `read`, `grep`, `splice`, and `write`.
- Key ideas:
  - Read-before-edit gating: modifying an existing file requires a prior hash stamp from `read` or `grep`; failed edits do not revoke authorization as long as the file has not changed.
  - Leading-word anchors and move macros: `splice` pairs line numbers with leading tokens (e.g., `12 pub`) and supports `@@COPY(a..b)@@` / `@@CUT(a..b)@@` to move code without rewriting it in output tokens.
  - Batch dry-run checks and deferred formatting: edits within a round run syntax checks without shifting line numbers mid-round; formatting, static checks, and targeted tests run at commit time.
  - 18 languages with zero parser dependencies: delegates to installed local toolchains (`rustfmt`, `cargo`, `ruff`, etc.) and degrades silently when missing.
  - Overflow archiving: oversized tool output is stored in the `artifacts` table behind a 4-char `#abcd` ref that expands transparently to a temp file path in shell commands.
- Relevant keys:
  - `config.server.agent.tools.fs.langSupport` (default `true`)
  - `config.server.agent.tools.grep.deepMax` / `foldMax` (default `6` / `25`)
  - `config.server.agent.tools.outputMaxLines` / `outputMaxBytes` (default `120` / `32768`)

### 9.3 Command Guard and Process-Tree Containment Instead of Sandboxing

- Instead of OS sandboxes that break compilers and local databases, MyPi uses three pragmatic layers:
  1. Atomic command guard: splits commands by shell dialect after alias and `#ref` expansion into `Block` (catastrophic commands) and `Warn` (cross-workspace deletes, destructive git ops).
  2. Optional human audit: when `auditYourself` is enabled, `Warn`-tier actions pause for one-time approval.
  3. Process-tree containment: every child runs inside its own session group / Windows Job Object so interrupts and exits cleanly reap the entire tree.
- Relevant keys:
  - `config.server.agent.tools.auditYourself` (default `false`)
  - `config.server.agent.tools.shell` / `shellTimeout` (auto-detect / `600` seconds)
  - `config.server.agent.tools.aliases`

### 9.4 Range Indexing, Zero-Copy Blocks, and Branch Rewinds

- `turns.blocks` stores closed ranges (e.g., `[[1, 4], [9, 12]]`) pointing into immutable, zero-copy shared `blocks`.
- Forking a rewind (`pruneOnRewind = false`) only writes lightweight `turns` rows copying prefix ranges; garbage collection (`sweep`) keeps every block referenced by any live turn.
- Compaction borrows tail blocks via `borrowed` turns and only summarizes the replaced range; if the summary is longer than the original, it is discarded.
- Relevant keys:
  - `config.server.pruneOnRewind` (default `false` for branching rewind; `true` prunes in place)
  - `config.server.request.compact.retainTail` / `instructionFile`

### 9.5 Zero-Framework WebUI and Single-Port Bridge

- The WebUI is 100% vanilla HTML/CSS/JS embedded into the binary and extracted to `~/.config/mypi/webui/` on first run.
- `mypi --bridge` serves static WebUI assets, HTTP/SSE, and WebSocket on one port, enforcing per-adapter capabilities from `adapters.yml` (thinking visibility, tool visibility, chunking, forbidden actions, `host/attach` keep-alive).
- Relevant files: `~/.config/mypi/adapters.yml`, `~/.config/mypi/webui/keymaps.json`, `~/.config/mypi/webui/styles/02-tokens.css`.

### 9.6 Headed Browser and 32 Site Rulesets

- Headless browsers easily trigger anti-bot checks and lose logins, while raw HTML wastes context on navbars and ads. MyPi launches a headed browser with a persistent profile directory so humans can handle verification directly, and applies 32 regex site rulesets to turn pages into clean Markdown.
- Relevant keys:
  - `config.server.agent.tools.browser.{bin, profileDir, idleSecs, extraArgs}`
  - `~/.config/mypi/web-rules.json` and `web-rulesets/*.json`
