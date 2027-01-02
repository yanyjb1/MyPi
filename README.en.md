<h1 align="center">MyPi</h1>

<p align="center">
  A lightweight, low-memory, multi-client Rust coding agent — one single binary packing the background session server, native terminal UI (TUI), HTTP/WebSocket bridge, and a 100% native framework-free WebUI.
</p>

<p align="center">
  <a href="README.md">中文文档</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange" alt="Rust 1.85+" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache-2.0" />
  <img src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey" alt="Platform: Linux | Windows | macOS" />
</p>

<p align="center">
  HTTP, context, and a thin tool loop.<br/>
  Beyond tokens, that's all you pay for in MyPi.
</p>

![MyPi TUI Demo](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/random_demo.png)

<details>
<summary>More screenshots (tool cards and startup view)</summary>

![MyPi Grep and Tool Cards](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/grep_full.png)

![MyPi Startup View](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/empty_tui.png)

</details>

## Crafted with Care

> An agent that stays out of the agent's way.

### Tiny footprint

A fully synchronous runtime free of `tokio`, `syntect`, `ureq`, and similar heavy crates: single binary under 30 MiB (~14 MiB on Linux), ~11 MB RSS per TUI, and 0.00% idle CPU. No matter how long the session gets, scrolling, folding/unfolding, and resuming history stay imperceptibly fast. See [Benchmarks](#benchmarks).

RSS, CPU, disk space — MyPi respects your machine, and keeps your agent in check with fine-grained `shell` approval (set `config.server.agent.tools.auditYourself` to `true`).

### Multi-frontend by design

Every frontend shares the same background server and relay buffer. Open multiple frontends on the same session and the turn currently streaming picks up seamlessly.

The open bridge ships with a native WebUI and exposes standard HTTP/WebSocket APIs — Telegram, WeChat, or any language that speaks HTTP can build or plug in the frontend you want.

### Built to be reshaped

Almost every customization works without recompiling. Invoke the built-in `diy-mypi` skill and tell MyPi what to change ("switch theme", "tweak WebUI colors", "adjust retry interval") — restart and it takes effect. You can also read [DIY.en.md](DIY.en.md) directly.

System prompts, compaction prompts, and enabled tool sets can all be customized via profiles.

Built-in tools: `read`, `grep`, `splice/edit`, `write`, `cd`, `alias`, `shell`, `kairos`, `mcp`, `task(subagent)/final`, `browser`, `search`, `fetch`, `todo`, `memo`, `skill`, `context`.

Do not want a tool, language, or search provider? MyPi uses a registry model: unregister it, delete the folder, and rebuild — compile and benchmark both finish in under ten minutes. (Adding one works the same way.)

### True branching rewind with zero-copy history

A single SQLite database stores your conversation history with no repeated copying. Rewinds, compactions, and forks only update mapping references and share immutable underlying blocks. Use `config.server.pruneOnRewind` to choose between keeping branches or pruning them to reclaim space (also supports lossless import of multi-branch DeepSeek Web conversations).

### Code-first tool suite

`read` / `grep` / `splice/edit` / `write` work together (read-before-edit guards, line anchors, and batched transactions), combining a built-in static syntax parser with external binaries for both speed and accuracy — skipped cleanly when not installed. Turn it off via `config.server.agent.tools.fs.langSupport`.

### Human-in-the-loop headed browser

Connects to your local browser (BiDi / CDP) to reuse real login state and hand off CAPTCHAs to you, with 32 built-in site rulesets (CSS-path selectors, customizable for your own sites) that distill web pages into clean Markdown. Click, scroll, screenshot, and research — let your agent do the legwork.

### Multi-agent orchestration (experimental)

Define roles, concurrency, repetitions, state machines, parameter matrices, and clean-slate probes in a `*.orchestrator.yml` or `*.orch.yml` file:

```sh
mypi conduct target.orchestrator.yml
mypi conduct target.orchestrator.yml --web           # Launch the live web spectator view
mypi conduct target.orchestrator.yml --web --resume  # Resume from a checkpoint
```

Start multi-agent runs right away!

If you would like to use this project's orchestrator (`mypi conduct`) for multi-agent simulation in academic research, please refer to [docs/REPLICATION.en.md](docs/REPLICATION.en.md) for replication packaging.

## Non-goals

1. No legacy PowerShell support on Windows — only [PowerShell 7+](https://github.com/powershell/powershell) or [niubash](https://github.com/unixwin/niubash). (Windows users should install one of them and add it to `PATH` first.)
2. No half-baked file-snapshot rollback, no embedded heavy document parsers like PDF, no LSP or built-in IDE — the harness does only what a harness should do.
3. No built-in login wizards or OAuth flows — users explicitly configure their own providers, models, context windows, and keys.

## Quick Start

### 1. Install

#### Download Prebuilt Binary

Download the prebuilt single binary for your platform (Linux / Windows / macOS) from [GitHub Releases (Latest)](https://github.com/yanyjb1/MyPi/releases/latest) and place it on your `PATH`. No runtime files or external dependencies are required.

#### Build from Source

Requires Rust 1.85 or newer (edition 2024):

```sh
# Default build (includes the browser tool family)
cargo build --release

# Minimal build (without browser control)
cargo build --release --no-default-features

# Release profile (full LTO + strip, smallest binary)
cargo build --profile dist
```

Optional Cargo features:

- `browser` (default): headed browser debugging clients (BiDi / CDP) and HTML distillation.
- `image` (default): automatic image resizing and compression in `read` to shrink image payloads.
- `acp` (off by default): ACP client and server support.
- `figures_in_tui` (off by default): terminal image viewer (`/figures`, supporting Kitty / Sixel / iTerm2 / half-block rendering).

### 2. Configure a Model

MyPi uses explicit configuration and never guesses hidden keys. The first run seeds template files in your config directory; edit `models.yml` with your own endpoint and key:

- Linux: `~/.config/mypi/models.yml`
- macOS: `~/.config/mypi/models.yml`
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
          subagent: true
          multiply:
            - rate: 2
              window: "9:00-18:00"
          currency: CNY
          cost:
              input: 1
              output: 4
              cacheRead: 0.02
              cacheWrite: 0.0
```

- `protocol` supports `openai-completion`, `openai-deepseek`, `openai-response`, `anthropic-messages`, and `google-gemini`. (For more common gateway recipes, see [DIY.en.md](DIY.en.md#23-custom_headers-placeholders-and-common-gateway-recipes).)
- `apiKey` supports plain text or `${ENV_VAR}` expansion; set `authHeader: false` for unauthenticated local gateways.

Use `config.yaml` to control more settings including the default model, for example:

```yaml
config:
  ui:
    lang: en
```

### 3. Run

```sh
mypi           # Open the native TUI (automatically starts the background server if needed)

mypi --bridge  # Start the local WebUI and multi-client bridge (default http://127.0.0.1:8737, configurable port)
```

## Everyday Usage

### CLI Options

```sh
mypi                          # Open the native TUI in the current directory
mypi --resume                 # Open the session picker (Tab toggles current directory vs. all directories)
mypi attach <id>              # Attach directly to a stored session by ID
mypi --model <provider:id>    # Override the model for this launch only
mypi --bridge                 # Start the WebUI and adapter bridge (add --lan to expose on LAN)
mypi --server                 # Run the headless background server alone (auto-exits when the last client leaves)
mypi --bench                  # Run the isolated benchmark suite (use --rate N to scale load)
```

### TUI Slash Commands and Shortcuts

Common slash commands:

```sh
/resume                       # Switch or resume a stored session
/switch <provider:model>      # Hot-switch models mid-session
/compact [retain_chars] [focus]  # Compact conversation context
/profile <name>               # Switch profile (system prompt, tool allowlist, etc.)
/effort <level>               # Adjust reasoning effort
/hub                          # Inspect and switch to subagent sessions
/skills <name>                # Activate a built-in or custom skill
/memo                         # Inspect or write session notes
/new                          # Start a new session
/q                            # Quit the current client
```

Core shortcuts:

- Double-tap `Esc`: open the session history tree (rewind, fork, and filter); single `Esc` while streaming interrupts generation
- `Ctrl+T`: toggle thinking blocks
- `Ctrl+O`: toggle tool call cards
- `Ctrl+Up` / `Ctrl+Down`: jump between message blocks
- `Ctrl+PageUp` / `Ctrl+PageDown`: jump to top / bottom of history

## Customization and Ecosystem

You do not need to read the docs front to back to customize MyPi — invoke `/skills diy-mypi` inside MyPi or simply tell the agent what you want to change (add a model, pick one of the 8 built-in syntax themes, tweak native WebUI styles, create a profile, or wire a bot adapter), and the built-in `diy-mypi` skill edits it according to project conventions.

Additional out-of-the-box tooling:

- Hot-editable WebUI: `mypi --bridge` unpacks native HTML/CSS/JS to `<config_dir>/webui/` on first launch; edit and refresh with no build step.
- External adapters: `adapters/` ships zero-heavy-dependency Python examples (Telegram, WeChat, Supervisor CLI) managed via `adapters.yml`.
- History import: `scripts/import_deepseek.py` imports branched conversations exported from DeepSeek Web losslessly into MyPi's SQLite store.

For full customization references, three-layer config precedence, and source-level extension rules, see [DIY.en.md](DIY.en.md) and [MAP.md](MAP.md).

## Benchmarks

Cross-platform (Linux / Windows / macOS across x86_64 / arm64 / i686) figures are generated by running `mypi --bench` on the GitHub Actions binaries; see [BENCHMARK.en.md](https://github.com/yanyjb1/MyPi/blob/bench/BENCHMARK.en.md) for the full report.

You can run `mypi --bench` on your own machine anytime to test it yourself, and pass `--rate N` to scale up to your target load.

## License

MyPi is licensed under the Apache License 2.0; see [LICENSE](LICENSE). View third-party license notices via `mypi --licenses` or in [docs/THIRD_PARTY_LICENSES.txt](docs/THIRD_PARTY_LICENSES.txt).
