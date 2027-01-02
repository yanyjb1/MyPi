# WebUI Hot Customization Reference

`mypi --bridge` seeds the built-in WebUI into `<config_dir>/webui/` on first launch and serves files from disk on every request. Refresh the browser (`F5`) to see changes immediately; delete a seeded file to fall back to the compiled copy.

## Sweet Spots (Zero-Build Hot Edits)

- Theme colors, fonts, reading column width, syntax palette: `<config_dir>/webui/styles/02-tokens.css` (CSS variables such as `--accent`).
- Global shortcuts: `<config_dir>/webui/keymaps.json` (defaults: `Ctrl+Alt+O` folds tool cards, `Ctrl+Alt+Y` folds thinking blocks).
- Tweaking existing page layout or behavior: edit existing `.html`, `styles/*.css`, or `js/*.js` native ES modules directly.

## Hard Limits of Hot Editing

1. No new unbundled files: `src/ui/bridge/adapter/web.rs` checks `PAGE.get_file(asked)` against the compile-time `include_dir!` manifest before reading disk. Any brand-new file placed in `<config_dir>/webui/` returns `404`.
2. Extension whitelist: only `.html`, `.css`, `.js`, and `.json` are served; images, fonts, and other assets are not served by the WebUI static route.

## Adding New Files or Panels (Source Build Required)

To add new files or a right-drawer panel, edit `src/ui/bridge/adapter/web/` in the repository and recompile:
- Keep 100% native HTML/CSS/JS with no framework or bundler.
- Keep every single file under 800 lines.
- Register new panels via `PanelRegistry` with `{ id, label, css, template(), load(session), fill(node, session) }` and trigger them by command into `#panel`; never add panel toggle buttons to `.panel-head` or `panel.css`.
- Run `cargo test --test architecture` after Rust changes.
