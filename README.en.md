# MyPi

A lightweight, low-memory, multi-client Rust coding agent — one single binary packing the background session server, native terminal UI (TUI), HTTP/WebSocket bridge, and a 100% native framework-free WebUI.

[中文文档](README.md) · [DIY Guide](DIY.md) · [Benchmark Notes](src/bench/README.md) · [Source Map](MAP.md)

![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)
![Platform: Linux | Windows | macOS](https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey)

![MyPi TUI Demo](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/random_demo.png)

<details>
<summary>More screenshots (tool cards and startup view)</summary>

![MyPi Grep and Tool Cards](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/grep_full.png)

![MyPi Startup View](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/empty_tui.png)

</details>

## Why MyPi

- Tiny footprint: no async runtime (no tokio), plain synchronous threads with explicit memory return; a single TUI averages ~11 MB RSS and 0.00% idle CPU.
- One server, many front ends: native TUI, browser WebUI, Telegram, WeChat, and automation supervisor scripts share the same background server and SQLite database in real time.
- True branching rewind with zero-copy storage: rewinds and compactions share immutable underlying blocks, letting you fork, compare, and jump across conversation branches without duplicating data (with support for importing DeepSeek Web conversations).
- Code-first tool suite: `read` / `grep` / `splice` / `write` work together with read-before-edit guards, line anchors, and batched transactions, paired with command guards and process-tree cleanup.
- Human-in-the-loop headed browser: connects to your local browser via BiDi / CDP to reuse real login state, lets you handle CAPTCHAs directly, and distills web pages into clean Markdown with 29 built-in customizable site rulesets.
- Built to be reshaped: almost every customization is plain text with zero recompilation. Ask MyPi directly with the built-in `diy-mypi` skill ("add a model", "switch theme", "tweak WebUI colors") and it edits the config safely for you.

## Benchmarks

Measured on a Linux x86_64 test machine via `mypi --bench --quick` (5 concurrent standalone TUI processes, 3,850 HTTP requests total, 1M context window / 800k auto-compaction, up to 200k CJK chars per turn):

| Metric | Result |
| --- | --- |
| Cold start (including server boot) | 30.93 ms |
| Warm start (attaching to running server) | 10.07 ms |
| Server RSS (5 concurrent sessions, avg / peak) | 34.7 / 56.9 MB |
| Per-process TUI RSS (avg / peak) | 11.2 / 28.8 MB |
| Session resume first-frame latency | 7.72 ~ 20.38 ms |
| History scroll frame time (p80 / p99) | 0.34 ~ 0.47 / 1.21 ~ 1.95 ms |
| Idle CPU (server / TUI) | 0.00% / 0.00% |

You can run `mypi --bench --quick` on your own machine anytime to test it yourself.

## Quick Start

### 1. Install

Download the prebuilt single binary for Linux, Windows, or macOS from GitHub Releases and place it on your `PATH`. No runtime files or external dependencies are required.

Windows prerequisite: on Windows, MyPi only supports PowerShell 7+ (`pwsh.exe`, not the legacy Windows PowerShell 5.1) or niubash (`niu.exe`, a Rust-based shell). Because the default profile enables the `shell` tool, MyPi will fail to start under the default configuration unless at least one of them is installed and on `PATH`.

To compile from source instead, see "Build from Source" below.

### 2. Configure a Model

MyPi uses explicit configuration and never guesses hidden keys. The first run seeds template files in your config directory; edit `models.yml` with your own endpoint and key:

- Linux: `~/.config/mypi/models.yml`
- Windows: `%APPDATA%\mypi\models.yml`

Minimal working example:

```yaml
providers:
  DS:
    baseUrl: https://api.deepseek.com/v1
    protocol: openai-deepseek
    apiKey: ${DEEPSEEK_API_KEY}
    authHeader: true
    models:
        - id: deepseek-flash
          name: DSV4.1F1214
          contextWindow: 1048576
          maxOutputTokens: 393216
          reasoningEfforts: [low, high, max]
          vision: true
          cost:
              input: 1
              output: 4
              cacheRead: 0.02
              cacheWrite: 0.0
```

- `protocol`: `openai-completion` (sends `max_completion_tokens`) or `openai-deepseek` (sends `max_tokens`).
- `apiKey`: plain text or `${ENV_VAR}` expansion; set `authHeader: false` for unauthenticated local gateways.
- `contextWindow` and `maxOutputTokens`: required per model to drive the context gauge, compaction, and output cap.

To pin your default model and UI language, add `config.yaml` in the same directory:

```yaml
config:
  ui:
    lang: en
  server:
    api:
      defaultModel: "DS:deepseek-flash"
```

### 3. Run

```bash
# Open the native TUI (automatically starts the background server if needed)
mypi

# Start the local WebUI and multi-client bridge (default http://127.0.0.1:8737)
mypi --bridge
```

## Everyday Usage

### Common CLI Commands

| Command | Description |
| --- | --- |
| `mypi` | Open the native TUI in the current directory |
| `mypi --resume` | Open the session picker (`Tab` toggles current directory vs. all directories) |
| `mypi attach <id>` | Attach directly to a stored session by ID |
| `mypi --model <provider:id>` | Override the model for this launch only |
| `mypi --bridge` | Start the WebUI and adapter bridge (add `--lan` to expose on LAN) |
| `mypi --server` | Run the headless background server alone (auto-exits when the last client leaves) |
| `mypi --bench --quick` | Run the isolated quick benchmark suite |

### TUI Slash Commands and Shortcuts

Common slash commands:

- `/resume`: switch or resume a stored session
- `/switch <provider:model>`: hot-switch models mid-session
- `/compact [retain_chars] [focus]`: compact conversation context
- `/profile <name>`: switch profile (system prompt, tool allowlist, overrides)
- `/effort <level>`: adjust reasoning effort
- `/hub`: inspect and switch to subagent sessions
- `/skills <name>`: activate a built-in or custom skill
- `/memo`: inspect or write session notes
- `/new` / `/q`: start a new session / quit the client

Core shortcuts:

- Double-tap `Esc`: open the session history tree (rewind, fork, and filter); single `Esc` while streaming interrupts generation
- `Ctrl+T`: toggle thinking blocks
- `Ctrl+O`: toggle tool call cards
- `Ctrl+Up` / `Ctrl+Down`: jump between message blocks
- `Ctrl+PageUp` / `Ctrl+PageDown`: jump to top / bottom of history

## Customization and Ecosystem

You do not need to memorize config schemas to customize MyPi — invoke `/skills diy-mypi` inside MyPi or simply tell the agent what you want to change (add a provider, pick one of the 8 built-in syntax themes, tweak WebUI CSS, create a profile, or wire a bot adapter), and the built-in `diy-mypi` skill guides the edits safely.

Additional out-of-the-box tooling:

- Hot-editable WebUI: `mypi --bridge` unpacks native HTML/CSS/JS to `<config_dir>/webui/` on first launch; edit and refresh with no build step.
- External adapters: `adapters/` ships zero-heavy-dependency Python examples (Telegram, WeChat, Supervisor CLI, Quark Drive CLI) managed via `adapters.yml`.
- History import: `scripts/import_deepseek.py` imports branched conversations exported from DeepSeek Web directly into MyPi's SQLite store.

For full customization references, four-layer config precedence, and source-level extension rules, see [DIY.md](DIY.md) and [MAP.md](MAP.md).

## Build from Source

Requires Rust 1.85 or newer (edition 2024):

```bash
# Default build (includes the browser tool family)
cargo build --release

# Minimal build without browser control or HTML reader
cargo build --release --no-default-features

# Release profile (full LTO + strip, smallest binary)
cargo build --profile dist
```

Optional Cargo features:

- `browser` (default): headed browser debugging clients (BiDi / CDP) and HTML distillation.
- `figures_in_tui` (off by default): terminal image viewer (`/figures`, supporting Kitty / Sixel / iTerm2 / half-block rendering).

## License

MyPi is licensed under the Apache License 2.0; see [LICENSE](LICENSE). View third-party license notices via `mypi --licenses` or in [docs/THIRD_PARTY_LICENSES.txt](docs/THIRD_PARTY_LICENSES.txt).
