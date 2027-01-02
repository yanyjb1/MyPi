# MyPi DIY Guide

One of MyPi's core goals is being easy to inspect and reshape: almost every customization works without recompiling Rust, just by editing plain text files in your config directory. For day-to-day changes (config, models, profiles, or WebUI tweaks), you can also run `/skills diy-mypi` inside MyPi and let the agent handle it.

Config directory locations:
- If `MYPI_CONFIG_DIR` is set, all config files read and write only that directory (project-local `.mypi/` is not overlaid).
- Linux / macOS: `~/.config/mypi/` (history database defaults to `~/.local/share/mypi/history.db`).
- Windows: `%APPDATA%\mypi\` (history database defaults to `%LOCALAPPDATA%\mypi\history.db`).

Fully isolate an experimental environment without touching your daily config or history database:

```sh
MYPI_CONFIG_DIR=/tmp/mypi-exp XDG_DATA_HOME=/tmp/mypi-exp-data mypi
```

---

## 1. `config.yaml` Field Reference

`config.yaml` resolves per key across three layers from highest to lowest priority (an invalid key warns and falls back to the next layer rather than failing startup):
1. Project local: `<cwd>/.mypi/config.yaml` (startup directory only; never walks parent directories)
2. Global config dir: `config.yaml`
3. Built-in defaults (defined in `src/server/config/schema.rs`)

All keys live under top-level `config:`. Each entry below lists its valid type, default value, and whether it affects memory or application behavior.

### 1.1 Model, Request, and Retry (Network and Streaming Behavior)

- `server.api.defaultModel` (`string | null`, default `null`): default `provider:model_id` for new sessions; `/model` in TUI writes back here.
- `server.request.streaming` (`"immediate" | "buffered"`, default `"immediate"`): controls streaming delivery; `immediate` pushes every chunk, `buffered` emits once per completed block.
- `server.request.maxRetries` (`int`, default `10`): maximum retry attempts after the first failed request.
- `server.request.retryInterval` (`int` secs, default `30`): wait interval between retries.
- `server.request.retryTimeout` (`int` secs, default `120`): timeout waiting for response headers per attempt.

### 1.2 Compaction and History Branching (Context and Storage Behavior)

- `server.pruneOnRewind` (`bool`, default `false`): controls rewind behavior; `false` forks a new branch with zero-copy shared blocks, `true` prunes history in place.
- `server.request.compact.retainTail` (`int` chars, default `0`): trailing characters kept verbatim during compaction; `0` summarizes the entire history.
- `server.request.compact.instructionFile` (`string | null`, default `null`): global compaction prompt file; a profile's own `compact.md` takes precedence.

### 1.3 Agent Loop and Subagents (Execution Caps, Memory, and Automation)

- `server.agent.loop.maxToolCalls` (`int | false`, default `20000`): cap on tool-call rounds per loop; `false` disables the cap.
- `server.agent.loop.scrooge` (`bool`, default `false`): forbids switching models mid-session to protect prompt cache and billing consistency.
- `server.agent.loop.autoPrepare` (`bool`, default `false`): prepends workspace preparation to a session's first message and to the first message after compaction.
- `server.agent.skillAutoInjection` (`bool`, default `true`): injects available skill names and descriptions into a new session's first message.
- `server.agent.subagent.maxToolCalls` (`int`, default `1000`): max non-`final` tool calls one subagent (`task`) may make.
- `server.agent.subagent.timeoutSecs` (`int` secs, default `3600`): max runtime per sub-session before automatic termination.
- `server.agent.subagent.templateAutoInjection` (`bool`, default `true`): injects available global subagent template names into a new session's system prompt.

### 1.4 Tools, Shell, and Guardrails (Tool Behavior, Truncation, and Background Memory)

- `server.agent.tools.shell` (`string | null`, auto-detected and written on first start): command execution backend. Unix accepts `bash`, `zsh`, `sh`, `busybox` (probe order: `$SHELL` -> `bash` -> `zsh` -> `sh` -> `busybox`); Windows accepts `pwsh`, `niu`.
- `server.agent.tools.shellTimeout` (`int` secs, default `600`): timeout for a single shell command.
- `server.agent.tools.auditYourself` (`bool`, default `false`): approval gate; `false` runs `Warn`-tier commands with a warning, `true` pauses for user confirmation or allowlisting (`Block`-tier commands are always blocked).
- `server.agent.tools.outputMaxLines` (`int`, default `120`): max inline lines per tool result before archiving to `@abcd`.
- `server.agent.tools.outputMaxBytes` (`int`, default `32768`): max inline bytes per tool result before archiving (directly bounds context growth).
- `server.agent.tools.aliases` (`list[string]`, default `[]`): global shell aliases as `name=command`, fixed for every session.
- `server.agent.tools.memoFolder` (`string`, default `""`): export directory for `memo`; empty uses the OS downloads folder.
- `server.agent.tools.grep.deepMax` (`int`, default `6`): max grep items expanded in full.
- `server.agent.tools.grep.foldMax` (`int`, default `25`): grep items between `deepMax` and `foldMax` are sketched; beyond `foldMax` they fold to per-file counts.
- `server.agent.tools.fs.langSupport` (`bool`, default `true`): enables syntax parse gates, static checks, targeted tests, and commit-time formatting on FS writes; set `false` to skip all language tooling.
- `server.agent.tools.browser.bin` (`string | null`, default `null`): browser executable path (required before using `browser`).
- `server.agent.tools.browser.profileDir` (`string | null`, default `null`): persistent browser profile directory (preserves login state); empty defaults to `browser/profile` under the data dir.
- `server.agent.tools.browser.idleSecs` (`int` secs, default `600`): idle timeout before closing the browser process (affects resident RAM).
- `server.agent.tools.browser.extraArgs` (`list[string]`, default `[]`): extra argv appended to browser launch.
- `server.agent.tools.kairos.maxConcurrent` (`int`, default `4`): max concurrent `kairos` background jobs per session (affects concurrency and RAM).
- `server.agent.tools.kairos.timeoutSecs` (`int` secs, default `3600`): default background job timeout.
- `server.agent.tools.kairos.maxOutputBytes` (`int`, default `8388608`): max captured output bytes per background job (8 MiB, directly affects background RAM peak).
- `server.agent.tools.kairos.maxRetained` (`int`, default `8`): max completed unread background results retained per session (affects RAM).

### 1.5 Platform and IPC (Timezone, Home, and Transport)

- `server.platform.timezone` (`string | null`, default `null`): fixed UTC offset such as `UTC+8`, used for time-window billing multipliers and timestamps; empty uses the machine offset.
- `server.platform.home` (`string | null`, default `null`): overrides what `~` expands to everywhere; empty uses the OS home directory.
- `server.platform.ipc` (`"os" | "unix" | "pipe"`, default `"os"`): local IPC transport between clients and the server.

### 1.6 TUI Memory Cache, Layout, Theme, and Billing Display

Keys that directly affect TUI memory:
- `ui.tui.zone.main.history.cacheMargin` (`int`, default `64`): max rendered message blocks retained in the history product cache; higher speeds up long scrollback at the cost of RAM.
- `ui.tui.zone.main.history.overscan` (`int`, default `12`): extra blocks kept prefetched past viewport edges in the scroll direction.

Keys that affect TUI visuals and interaction:
- `ui.lang` (`"en" | "zh"`, default `"en"`): TUI interface language.
- `ui.tui.theme.syntax` (`string`, default `"titanium"`): syntax highlight theme name (8 built-in: `titanium`, `tokyo-night`, `dracula`, `gruvbox`, `monokai`, `nord`, `cyberpunk`, `synthwave`) or an absolute path to a custom JSON palette.
- `ui.tui.zone.main.history.focusLine` (`int`, default `3`): screen row from the top of the history zone where block jumps align.
- `ui.tui.zone.main.history.cardFoldBudget` (`int`, default `10`): rows allowed before a tool card folds (keeps first row, placeholder, and last 8 rows).
- `ui.tui.zone.main.history.scrollHeight` (`int`, default `5`): screen rows moved per mouse wheel notch.
- `ui.tui.zone.main.history.todoFold` (`bool | int`, default `false`): folds the task list (`true` = 8 rows, positive integer `N` = `N` rows).
- `ui.tui.zone.tree.cherishYourWords` (`bool`, default `false`): swaps `Enter` (default: fork/rewind) and `Shift+Enter` (default: focus) in `/tree` to prevent accidental rewinds.
- `ui.tui.zone.main.input.deco.gitScanInterval` (`int` secs, default `3`): git status polling interval for the statusline.
- `ui.tui.zone.main.reserved.usageAlign` (`"left" | "center" | "right"`, default `"center"`): horizontal alignment of the usage panel.
- `ui.tui.fx.currency` (`"CNY" | "USD"`, default `"CNY"`): display currency in the statusline cost pill.
- `ui.tui.fx.usdCny` (`float`, default `6.0`): USD-to-CNY conversion rate for display only.

---

## 2. `models.yml` Schema and Custom Headers

`models.yml` is loaded only from the global config directory (never from project `.mypi/`). Missing required fields or malformed YAML causes MyPi to refuse startup.

### 2.1 Provider Fields

Top-level only accepts `providers`, where each key is the provider name (the left half of `provider:model_id`):

- `baseUrl` (required, string): API base URL, must start with `http://` or `https://`.
- `protocol` (required, enum): `openai-completion`, `openai-deepseek`, `openai-response`, `anthropic-messages`, or `google-gemini`.
- `apiKey` (required, string): plain text key or `${ENV_VAR}` expansion; use `""` for unauthenticated local gateways. Any env var referenced via `${ENV_VAR}` is automatically stripped from `shell` and `kairos` subprocesses so the agent cannot read it.
- `models` (required, non-empty list): list of models served by this provider.
- `authHeader` (optional, bool, default `true`): `false` omits the `Authorization` header completely.
- `retry_statuses` (optional, list of int): extra HTTP status codes to retry in addition to built-in `429` (e.g. `[400, 403, 502, 503]`).
- `custom_headers` (optional, list of single-pair mappings): applied in order to add, override, or delete HTTP headers.

### 2.2 Model Fields

- `id` (required, string): wire model ID sent to the API.
- `contextWindow` (required, positive int): context window size in tokens.
- `maxOutputTokens` (required, positive int): max output tokens per request.
- `name` (optional, string): display name (defaults to `id`).
- `vision` (optional, bool, default `false`): whether the model accepts image inputs.
- `subagent` (optional, bool, default `false`): whether `task` may assign this model to child subagents.
- `reasoningEfforts` (optional, list of string): supported effort rungs among `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` (enables `/effort`).
- `currency` (optional, `"CNY" | "USD"`, default `"CNY"`): currency for `cost` prices.
- `cost` (optional, mapping): per-1M-token non-negative prices: `input`, `output`, `cacheRead`, `cacheWrite`.
- `multiply` (optional, list of rules): time-window or long-context billing multipliers; each rule needs `rate` (positive float) and at least one of `window` (e.g. `"9:00-18:00"`, evaluated in configured timezone) or `context_above` (token threshold). Highest rate wins per dimension; distinct dimensions multiply.
- `auto_compact` (optional, positive int): prompt token threshold to trigger automatic compaction.
- `sampling` (optional, mapping): optional `temperature` (`float`), `top_p` (`float`), and `seed` (`int`).

Full example:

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
        auto_compact: 140000
        sampling:
          temperature: 0.2
          seed: 42
        currency: CNY
        cost:
          input: 2.0
          output: 8.0
          cacheRead: 0.2
          cacheWrite: 2.5
        multiply:
          - rate: 2
            window: "9:00-18:00"
          - rate: 1.5
            context_above: 128000
```

### 2.3 `custom_headers` Placeholders and Common Gateway Recipes

Every request sends `User-Agent: mypi/<version>` and `Accept: application/json` by default. Naming a built-in header in `custom_headers` replaces it; setting its value to `""` removes it completely.

Six dynamic placeholders (usable bare or interpolated inside `"prefix-{{...}}"`):
- `uuid_<scale>`: 32 lowercase hex digits (no hyphens)
- `uuid4_<scale>`: 36-char hyphenated lowercase UUID v4
- `random<N>_<scale>`: 1 to 64 decimal digits
- `hex<N>_<scale>`: 1 to 64 lowercase hex digits
- `timestamp_<scale>`: Unix seconds
- `timestamp_ms_<scale>`: Unix milliseconds

Four refresh scales (`<scale>`):
- `session`: fixed for the session, reset on model switch
- `compact`: fixed per context window, reset after compaction
- `request`: fixed across retries of one turn
- `onetime`: regenerated on every HTTP attempt

Common gateway recipes (paste under your provider):

OpenRouter (app attribution):
```yaml
custom_headers:
  - HTTP-Referer: "https://github.com/your-org/your-app"
  - X-Title: "mypi"
```

OpenCode Go / Zen (session cache affinity):
```yaml
custom_headers:
  - x-opencode-session: "{{uuid4_session}}"
  - User-Agent: "mypi"
```

Anthropic / Claude Code proxy:
```yaml
custom_headers:
  - X-Claude-Code-Session-Id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

OpenAI / Codex proxy:
```yaml
custom_headers:
  - session-id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

Generic aggregation gateways (Bifrost / LiteLLM / LLMGateway):
```yaml
custom_headers:
  - x-session-id: "{{uuid4_session}}"
  - x-request-id: "{{uuid4_onetime}}"
```

W3C traceparent and anti-replay timestamp:
```yaml
custom_headers:
  - traceparent: "00-{{uuid_request}}-{{hex16_onetime}}-01"
  - X-Request-Timestamp: "{{timestamp_ms_onetime}}"
```

Drop built-in headers:
```yaml
custom_headers:
  - User-Agent: ""
  - Accept: ""
```

---

## 3. Profiles, Precedence, and Tool Allowlists

### 3.1 Discovery Precedence

Profiles resolve from highest to lowest priority (higher priority shadows lower priority with a warning):
1. Project local: `<cwd>/.mypi/profiles/` (skipped when `MYPI_CONFIG_DIR` is set)
2. Global config dir: `~/.config/mypi/profiles/` (Windows: `%APPDATA%\mypi\profiles\`)
3. Built-in profiles: `default`, `chat`, `webui`

Discovery rules:
- Any directory containing `system.md` is registered as a profile.
- Nested directories join path segments with `.` (for example `profiles/team/review/system.md` registers as `team.review`, selectable via `/profile team.review`).
- Duplicate profile names within the same root mark that name unusable.
- In `mypi --bridge`, `post/init` without an explicit `profile` defaults to the calling adapter's name (such as `webui`, `telegram`, `weixin`) and automatically falls back to `default` if not found.

### 3.2 Files Inside a Profile Directory

- `system.md` (required): overrides the system prompt.
- `compact.md` (optional): overrides the compaction prompt (supports `{{focus}}`). Takes precedence over `config.server.request.compact.instructionFile`, which in turn overrides built-in `default/compact.md`.
- `tools.yaml` (optional): allowlist of enabled tools; omitted or malformed falls back to all tools.

Example `tools.yaml` (shell-free coding assistant):

```yaml
enabled:
  - read
  - grep
  - splice
  - write
  - todo
  - memo
```

Note: `edit` and `splice` represent two ways to apply file edits. If both appear in `enabled`, `edit` is automatically dropped with a warning.

All 19 built-in tool names:
`read`, `grep`, `splice`, `edit`, `write`, `cd`, `alias`, `shell`, `kairos`, `mcp`, `task`, `final`, `browser`, `search`, `fetch`, `todo`, `memo`, `skill`, `context`.

Subagent templates live under `~/.config/mypi/agents/` (built-in: `explore`, `review`, `verify`, `worker`), using YAML front matter for `tools` and `{{var}}` placeholders in the body for the `task` tool.

---

## 4. `mypi conduct` (Orchestra) Usage and Companion Config

Orchestra is MyPi's multi-agent simulation frontend, driven by an external `judge` script with role templates, parameter matrices, and clean-slate probes.

Launch commands:

```sh
mypi conduct target.orchestrator.yml
mypi conduct target.orchestrator.yml --web            # Live web spectator view
mypi conduct target.orchestrator.yml --web --resume   # Resume from checkpoint
```

### 4.1 Basic Syntax (`*.orchestrator.yml` or `*.orch.yml`)

Top-level fields (`judge` and `roles` are required):

```yaml
judge: "python3 judge/judge.py"   # required; long-lived process started in the experiment dir
max_rounds: 60                    # optional, default 60
concurrency: 16                   # optional, shared online session cap across branches, default 16
retries: 3                        # optional, max inference retries per call, default 3
repeat: 1                         # optional, repeats per matrix combination, default 1
matrix:                           # optional, cartesian product of parameters
  model: ["provider:a", "provider:b"]
```

Roles (`roles`): supports concrete roles, CSV expansion (`from`), and count expansion (`count`):

```yaml
roles:
  host_a:
    profile: debate-pro           # required unless human: true
    label: Pro Speaker            # required, display name in web viewer and logs
    model: "{{model}}"            # optional, may reference matrix params; forbidden if human: true
    vars:                         # optional, fills {{key}} placeholders in profile system.md
      stance: support
  human_player:
    human: true                   # human takeover; single branch only and requires --web
    label: Human Player
  newbies:
    profile: probation-emp
    model: "{{model}}"
    from: data/newbies.csv        # header row required; label/model are reserved, rest become vars
  audience:
    profile: passerby
    count: 8                      # expands to audience_0..7 with name/index in vars
```

Probes (`probe`, optional): forks cleanly at specified rounds without polluting a role's main memory:

```yaml
probe:
  - at: [0, 3]                    # non-empty list of round indices
    when: before                  # before | after (required)
    who: [host_a, newbies]        # role names or template group names
    times: 1                      # optional, default 1
    ask:
      - "What is your honest assessment right now?"
```

Judge protocol (one JSON object per line over stdin/stdout; write debug logs to stderr):
- Events from engine to judge: `start` (`round`, `roles`, `params`), `load` (`state` on resume), `result` (file path and `{offset, len}` byte ranges), `end`.
- Seven built-in calls from judge to engine:
  - `say`: `{"to": "all" | "<role>", "text": "..."}` — enqueue into inbox without inference.
  - `wake`: `{"<role>": "prompt", ...}` — wake roles in parallel; returns `events.jsonl` path and `{offset, len}` ranges.
  - `probe`: trigger dynamic probes; returns `probes.jsonl` path and `{offset, len}` ranges.
  - `log`: `{"data": <json>}` — append a custom entry to `events.jsonl`.
  - `next_round`: run `after` probes, advance round, run next `before` probes.
  - `retry`: `{"role": "<role>"}` — non-destructively rewind the last wake and re-run (old reply stays in a branch).
  - `stop`: run `after` probes and end the branch.

Outputs default to `runs/<experiment>/`: `index.jsonl`, `<branch>/events.jsonl`, `<branch>/probes.jsonl`, `<branch>/checkpoint.json`.

### 4.2 Recommended Companion Config

For unattended batch simulations or social-science experiments, pair your project `.mypi/config.yaml` and global `models.yml` with:

- `config.server.agent.skillAutoInjection: false`: stops injecting skill indices into the first message so role-play prompts stay clean.
- `config.server.agent.subagent.templateAutoInjection: false`: stops injecting subagent template names into role system prompts.
- `config.server.agent.loop.autoPrepare: false`: keeps workspace summary injection off.
- `config.server.pruneOnRewind: false`: keeps branching rewind enabled so judge `retry` preserves old replies cleanly.
- `config.server.agent.tools.auditYourself: false`: avoids blocking unattended runs on manual command approval.
- `config.server.request.maxRetries` / `retryInterval` / `retryTimeout`: raise retry and timeout budgets for high-concurrency matrix sweeps.
- `models.yml` `retry_statuses` (e.g. `[400, 403, 502, 503]`) and `sampling` (`temperature`, `seed`) for reliability and reproducibility.

---

## 5. WebUI Hot Customization (Sweet Spots and Limits)

`mypi --bridge` seeds the built-in native WebUI into `~/.config/mypi/webui/` on first launch. On every browser request, the bridge reads from disk first — edit and press `F5` with zero build step. Deleting a seeded file falls back to the compiled-in copy.

### 5.1 Sweet Spots (Safe Zero-Build Hot Edits)

- Colors, fonts, reading column width, syntax palette: edit CSS variables in `~/.config/mypi/webui/styles/02-tokens.css` (such as `--accent`).
- Global shortcuts: edit `~/.config/mypi/webui/keymaps.json` (defaults: `Ctrl+Alt+O` folds all tool cards, `Ctrl+Alt+Y` folds all thinking blocks).
- Layout and UI tweaks: directly edit existing `.html`, `styles/*.css`, or `js/*.js` native ES modules.

### 5.2 Hard Limits

1. Cannot add brand-new unbundled files on disk: `src/ui/bridge/adapter/web.rs` checks `PAGE.get_file(asked)` against the compile-time `include_dir!` manifest before reading disk. Any new file placed only in `~/.config/mypi/webui/` returns `404`.
2. Extension whitelist: only `.html`, `.css`, `.js`, and `.json` files are served; images, fonts, and other static assets are not served by this route.
3. To add new files or a new right-drawer panel, edit `src/ui/bridge/adapter/web/` in the repository and recompile:
   - Keep 100% native HTML/CSS/JS with no framework or bundler, under 800 lines per file.
   - Register new panels via `PanelRegistry` with `{ id, label, css, template(), load(session), fill(node, session) }`, triggered into `#panel` by command; never add panel toggle buttons to `.panel-head` or `panel.css`.

---

## 6. HTTP Bridge Protocol and `adapters.yml`

`mypi --bridge` serves static WebUI files, HTTP RPC, SSE streams, and WebSockets on a single port (default `127.0.0.1:8737`; add `--lan` to listen on LAN). Reference zero-dependency Python adapters live under `adapters/` (`telegram`, `weixin`, `supervisor`).

### 6.1 Transport and Authentication

- `GET /<path>`: serves whitelisted WebUI files (`/` maps to `index.html`).
- `POST /` (max body 8 MiB): sends one JSON frame; requires header `X-Bridge-Adapter: <name>` matching an entry in `adapters.yml`.
- A `POST` with `kind: "subscribe"` and `name: "watch"` upgrades the response into an SSE stream (`text/event-stream`).
- WebSocket connections support bidirectional frames and live streaming.

### 6.2 Frame Format and All Legal Route Names

Every message on the wire is a single JSON object:

```json
{
  "kind": "call",
  "name": "sessions",
  "payload": {}
}
```

`payload` is always a JSON object (empty `{}` is valid). Five `kind`s and all legal `name`s:

1. `call` (read-only):
   - `init`, `blocks`, `meta`, `usage`, `todo`, `memo`, `children`, `config`, `pools`, `sessions`
2. `post` (write):
   - `init` (defaults `profile` to adapter name, falling back to `default`), `meta` (`name` dispatches `name`/`cwd`/`switch`/`effort`/`rewind`), `delete`, `memo`, `default_model`, `interrupt`, `audit`, `mailbox`
3. `subscribe` (turns and live stream):
   - `watch`, `submit`, `compact`
4. `host` (bridge-managed keepalive):
   - `attach` (`session`), `release` (`session`), `list`
5. `local` (host helpers):
   - `list`, `git`, `title`

Errors return JSON with an `error` object (`{"error": {"kind", "key", "args"}}` from server, or `{"error": {"code", "message"}}` from bridge). Exact per-route fields live in `src/server/api/{call,post,subscribe}/<name>.rs`.

### 6.3 `adapters.yml` Schema and Legal Fields

Located at `~/.config/mypi/adapters.yml`. Parsed with `#[serde(deny_unknown_fields)]`: unknown keys or an empty `adapters` map refuse bridge startup.

Legal keys:
- Top-level `port` (`u16`, optional, default `8737`): listening port.
- Top-level `adapters` (`map`, required, non-empty): per-adapter capability policies.
- Per-adapter keys (kebab-case):
  - `local-only` (`bool`, optional, default `false`): allow loopback peers only, even under `--lan`.
  - `thinking` (`bool`, optional, default `true`): forward thinking frames.
  - `tools` (`bool`, optional, default `true`): forward tool call frames.
  - `chunk` (`usize`, optional, default `0`): max characters per text frame (`0` = unlimited).
  - `command` (`string`, optional): subprocess managed alongside the bridge lifecycle.
  - `forbid` (`list[string]`, optional, default `[]`): rules formatted as `kind` or `kind/name`, where `kind` is one of `call`, `post`, `subscribe`.

Example:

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
