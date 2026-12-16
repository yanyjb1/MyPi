# WebUI, Adapters, and Source Extension Reference

## 1. WebUI Hot Customization (`<config_dir>/webui/`)

`mypi --bridge` unpacks the built-in WebUI into `<config_dir>/webui/` on first launch and serves files from disk directly (refresh browser with `F5` after editing):

- Colors, fonts, reading column width, syntax colors: `styles/02-tokens.css` (CSS variables such as `--accent`).
- Global shortcuts: `keymaps.json` (defaults: `Ctrl+Alt+O` folds all tool cards, `Ctrl+Alt+Y` folds all thinking blocks).
- Chat stream and UI logic: native ES modules under `js/` (no framework, no bundler, keep each file under 800 lines).
- Right-drawer panels: register via `PanelRegistry` with `{ id, label, css, template(), load(session), fill(node, session) }`. Panels are injected into `#panel` by commands; never add panel toggle buttons to `.panel-head` or `panel.css`.

## 2. Bridge Configuration (`<config_dir>/adapters.yml`)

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

- `local-only: true`: keeps an adapter restricted to localhost even when running `mypi --bridge --lan`.
- `forbid`: blocks specific bridge endpoints for that adapter.
- `command`: lets `mypi --bridge` manage the external adapter process lifecycle automatically.
- Reference zero-dependency Python adapters in the repo `adapters/` directory (`telegram`, `weixin`, `supervisor`, `quark`) and the HTTP/SSE/WS contract in `src/ui/bridge/API.md`.

## 3. Source-Level Extension (Inside MyPi Repository Only)

1. Read `MAP.md` and `DIY.md` first to locate the exact module.
2. Obey the one-way dependency matrix in `src/lib.rs` (`mod architecture`); register any new module edge in `ALLOWED` before compiling.
3. For new language support in the `fs` tool suite, add incremental slots under `src/server/agent/tools/fs/lang/guages/` (outline, highlight, dry-run parse, format, check, targeted test, module graph).
4. Keep single source files <= 800 lines (ideally <= 500), keep `mod.rs` free of business logic, and write single-line English `//` comments.
5. Run `cargo test` after any Rust change to verify architecture guards and end-to-end tests.
