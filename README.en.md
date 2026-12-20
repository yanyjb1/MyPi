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

## Quick Start

### 1. Install

> Windows prerequisite: to reduce shell syntax errors, MyPi on Windows only supports [PowerShell 7+](https://github.com/powershell/powershell) (`pwsh.exe`, not the legacy Windows PowerShell 5.1) or [niubash](https://github.com/unixwin/niubash) (`niu.exe`, a Rust-based shell). Because the default profile enables the `shell` tool, MyPi will fail to start under the default configuration unless at least one of them is installed and on `PATH`.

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
          cost:
              input: 1
              output: 4
              cacheRead: 0.02
              cacheWrite: 0.0
```

- `protocol` supports `openai-completion` and `openai-deepseek`.
- `apiKey` supports plain text or `${ENV_VAR}` expansion; set `authHeader: false` for unauthenticated local gateways.
- `contextWindow` and `maxOutputTokens` are required.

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

```sh
mypi           # Open the native TUI (automatically starts the background server if needed)

mypi --bridge  # Start the local WebUI and multi-client bridge (default http://127.0.0.1:8737, configurable port)
```

## Crafted with Care

> Still trimming the fat — there's always more to squeeze out!

### Tiny footprint
A fully synchronous runtime with no tokio, single binary < 30 MiB, ~11 MB RSS per TUI, and 0.00% idle CPU. See [Benchmarks](#benchmarks).

### Built for concurrency
Native TUI, browser WebUI, Telegram, WeChat, and automation supervisor scripts share the same background server and SQLite database in real time without breaking a sweat.

### Built to be reshaped
Almost every customization works without recompiling. Ask MyPi directly with the built-in `diy-mypi` skill ("switch theme", "tweak WebUI colors", "adjust retry interval") and it edits the config for you — restart and it takes effect. You can also read [DIY.md](DIY.md) directly.

### True branching rewind with zero-copy history
Rewinds and compactions share immutable underlying blocks. With branch retention enabled, you can fork, compare, and jump across conversation history without duplicating storage (and import DeepSeek Web conversations).

### Code-first tool suite
`read` / `grep` / `splice/edit` / `write` work together (read-before-edit guards, line anchors, and batched transactions) with a built-in static syntax parser for speed and accuracy.
Highly customizable `shell` command approval.

### Human-in-the-loop headed browser
Connects to your local browser (BiDi / CDP) to reuse real login state and let you take over on CAPTCHAs, with 29 built-in customizable site rulesets that distill web pages into clean Markdown.

### Open HTTP bridge

Exposes standard HTTP/WebSocket APIs with a built-in native WebUI, making it easy to plug in third-party clients and automation scripts.

### Multi-agent orchestration (experimental)

Define roles, concurrency, repetitions, state machines, parameter matrices, and clean-slate probes in a `*.orchestrator.yml` file:

```sh
mypi conduct target.orchestrator.yml
mypi conduct target.orchestrator.yml --web           # Launch the live web spectator view
mypi conduct target.orchestrator.yml --web --resume  # Resume from a checkpoint
```

Start multi-agent runs right away!

## Everyday Usage

### CLI Options

```sh
mypi                          # Open the native TUI in the current directory
mypi --resume                 # Open the session picker (Tab toggles current directory vs. all directories)
mypi attach <id>              # Attach directly to a stored session by ID
mypi --model <provider:id>    # Override the model for this launch only
mypi --bridge                 # Start the WebUI and adapter bridge (add --lan to expose on LAN)
mypi --server                 # Run the headless background server alone (auto-exits when the last client leaves)
mypi --bench --quick          # Run the isolated quick benchmark suite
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
- External adapters: `adapters/` ships zero-heavy-dependency Python examples (Telegram, WeChat, Supervisor CLI, Quark Drive CLI) managed via `adapters.yml`.
- History import: `scripts/import_deepseek.py` imports branched conversations exported from DeepSeek Web losslessly into MyPi's SQLite store.

For full customization references, four-layer config precedence, and source-level extension rules, see [DIY.md](DIY.md) and [MAP.md](MAP.md).

## Benchmarks

Cross-platform (Linux / Windows / macOS across x86_64 / arm64 / i686) figures are generated each nightly by running `mypi --bench --quick` on the freshly built binaries; see [BENCHMARK.en.md](https://github.com/yanyjb1/MyPi/blob/bench/BENCHMARK.en.md) for the full report.

You can run `mypi --bench --quick` on your own machine anytime to test it yourself.

## Citation & Replication

If you use MyPi's orchestrator (`mypi conduct`) in academic research, please cite it via [CITATION.cff](CITATION.cff) along with the exact commit hash used in your experiment. Recommended replication-package layout, secret-sanitizing rules, and prebuilt release steps are documented in [docs/REPLICATION.en.md](docs/REPLICATION.en.md).

## License

MyPi is licensed under the Apache License 2.0; see [LICENSE](LICENSE). View third-party license notices via `mypi --licenses` or in [docs/THIRD_PARTY_LICENSES.txt](docs/THIRD_PARTY_LICENSES.txt).
