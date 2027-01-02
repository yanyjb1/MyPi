# `config.yaml` Reference

## Precedence and Isolation

Resolved highest to lowest per key (an invalid key warns and falls back rather than failing startup):

1. Project local: `<cwd>/.mypi/config.yaml` (startup directory only; never walks upward; ignored if `MYPI_CONFIG_DIR` is set)
2. Global config dir: `~/.config/mypi/config.yaml` (Windows: `%APPDATA%\mypi\config.yaml`)
3. Built-in defaults (`src/server/config/schema.rs`)

Full sandbox isolation:

```sh
MYPI_CONFIG_DIR=/tmp/mypi-exp XDG_DATA_HOME=/tmp/mypi-exp-data mypi
```

All keys live under top-level `config:`.

## Model, Request, and Retry (Network and Streaming Behavior)

- `server.api.defaultModel` (`string | null`, default `null`): default `provider:model_id` for new sessions; `/model` writes here.
- `server.request.streaming` (`"immediate" | "buffered"`, default `"immediate"`): stream every chunk vs emit once per completed block.
- `server.request.maxRetries` (`int`, default `10`): retries after the first failed attempt.
- `server.request.retryInterval` (`int` secs, default `30`): delay between retries.
- `server.request.retryTimeout` (`int` secs, default `120`): wait limit for response headers per attempt.

## Compaction and History Branching (Context and Storage Behavior)

- `server.pruneOnRewind` (`bool`, default `false`): `false` forks a new branch with zero-copy shared blocks; `true` prunes in place.
- `server.request.compact.retainTail` (`int` chars, default `0`): tail characters kept verbatim on compaction; `0` summarizes whole history.
- `server.request.compact.instructionFile` (`string | null`, default `null`): global compaction prompt file; profile `compact.md` takes precedence.

## Agent Loop and Subagents (Execution Caps and Automation)

- `server.agent.loop.maxToolCalls` (`int | false`, default `20000`): cap on tool-call rounds; `false` disables cap.
- `server.agent.loop.scrooge` (`bool`, default `false`): forbid switching models mid-session.
- `server.agent.loop.autoPrepare` (`bool`, default `false`): prepend workspace preparation on a session's first message and first message after compaction.
- `server.agent.skillAutoInjection` (`bool`, default `true`): inject available skill names/descriptions on a new session's first message.
- `server.agent.subagent.maxToolCalls` (`int`, default `1000`): max non-`final` tool calls per child.
- `server.agent.subagent.timeoutSecs` (`int` secs, default `3600`): max runtime per sub-session.
- `server.agent.subagent.templateAutoInjection` (`bool`, default `true`): inject global subagent template names into a new session's system prompt.

## Tools, Shell, and Guardrails (Tool Behavior, Truncation, and Background Memory)

- `server.agent.tools.shell` (`string | null`, default auto-detected and saved): Unix accepts `bash`, `zsh`, `sh`, `busybox`; Windows accepts `pwsh`, `niu`.
- `server.agent.tools.shellTimeout` (`int` secs, default `600`): timeout per shell command.
- `server.agent.tools.auditYourself` (`bool`, default `false`): pause on `Warn`-tier commands for manual approval (`Block`-tier is always blocked).
- `server.agent.tools.outputMaxLines` (`int`, default `120`): max inline tool output lines before archiving to `#abcd`.
- `server.agent.tools.outputMaxBytes` (`int`, default `32768`): max inline tool output bytes before archiving (controls context growth).
- `server.agent.tools.aliases` (`list[string]`, default `[]`): global shell aliases as `name=command`.
- `server.agent.tools.memoFolder` (`string`, default `""`): export folder for `memo`; empty uses system downloads dir.
- `server.agent.tools.grep.deepMax` (`int`, default `6`): max grep items expanded in full.
- `server.agent.tools.grep.foldMax` (`int`, default `25`): max grep items sketched before folding to per-file counts.
- `server.agent.tools.fs.langSupport` (`bool`, default `true`): run external language tools (syntax parse gates, static checks, targeted tests, commit formatting) on FS writes.
- `server.agent.tools.browser.bin` (`string | null`, default `null`): browser executable path (required to launch browser tool).
- `server.agent.tools.browser.profileDir` (`string | null`, default `null`): persistent browser profile dir.
- `server.agent.tools.browser.idleSecs` (`int` secs, default `600`): close idle browser after this many seconds (affects RAM).
- `server.agent.tools.browser.extraArgs` (`list[string]`, default `[]`): extra argv appended when launching browser.
- `server.agent.tools.kairos.maxConcurrent` (`int`, default `4`): max concurrent background jobs per session (affects concurrency and RAM).
- `server.agent.tools.kairos.timeoutSecs` (`int` secs, default `3600`): default background job timeout.
- `server.agent.tools.kairos.maxOutputBytes` (`int`, default `8388608`): max captured bytes per background job (8 MiB, affects RAM).
- `server.agent.tools.kairos.maxRetained` (`int`, default `8`): max completed unread job results kept per session (affects RAM).

## Platform

- `server.platform.timezone` (`string | null`, default `null`): fixed UTC offset such as `UTC+8`; empty uses machine offset.
- `server.platform.home` (`string | null`, default `null`): override `~` expansion target.
- `server.platform.ipc` (`"os" | "unix" | "pipe"`, default `"os"`): local IPC transport.

## TUI Memory, Theme, Layout, and Billing Display

Memory controls:
- `ui.tui.zone.main.history.cacheMargin` (`int`, default `64`): rendered product blocks retained in TUI history cache.
- `ui.tui.zone.main.history.overscan` (`int`, default `12`): extra blocks prefetched past viewport edges.

Behavior and display controls:
- `ui.lang` (`"en" | "zh"`, default `"en"`): TUI display language.
- `ui.tui.theme.syntax` (`string`, default `"titanium"`): built-in theme name (`titanium`, `tokyo-night`, `dracula`, `gruvbox`, `monokai`, `nord`, `cyberpunk`, `synthwave`) or path to a custom JSON palette with 8 semantic slots (`comment`, `keyword`, `function`, `string`, `number`, `type`, `operator`, `punctuation`).
- `ui.tui.zone.main.history.focusLine` (`int`, default `3`): screen row index for block-jump focus alignment.
- `ui.tui.zone.main.history.cardFoldBudget` (`int`, default `10`): rows before a tool card folds.
- `ui.tui.zone.main.history.scrollHeight` (`int`, default `5`): rows moved per mouse wheel notch.
- `ui.tui.zone.main.history.todoFold` (`bool | int`, default `false`): fold todo list (`true` = 8 rows, `N` = `N` rows).
- `ui.tui.zone.tree.cherishYourWords` (`bool`, default `false`): swap `Enter` and `Shift+Enter` in `/tree` to prevent accidental rewind.
- `ui.tui.zone.main.input.deco.gitScanInterval` (`int` secs, default `3`): git status polling interval in statusline.
- `ui.tui.zone.main.reserved.usageAlign` (`"left" | "center" | "right"`, default `"center"`): usage panel alignment.
- `ui.tui.fx.currency` (`"CNY" | "USD"`, default `"CNY"`): display currency for cost pill.
- `ui.tui.fx.usdCny` (`float`, default `6.0`): USD-to-CNY display exchange rate.
