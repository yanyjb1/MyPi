# HTTP Bridge Protocol and `adapters.yml` Reference

`mypi --bridge` listens on a single port (default `127.0.0.1:8737`; pass `--lan` to expose on LAN) and serves WebUI static files, HTTP RPC, SSE streams, and WebSockets. Reference zero-dependency Python adapters live in `adapters/` (`telegram`, `weixin`, `supervisor`).

## Transport and Auth

- `GET /<path>`: serves whitelisted WebUI files (`/` maps to `index.html`).
- `POST /` (max body 8 MiB): sends one JSON frame; requires header `X-Bridge-Adapter: <name>` matching an entry in `adapters.yml`.
- `POST` with `kind: "subscribe"` and `name: "watch"` upgrades the response into an SSE stream (`text/event-stream`).
- WebSocket connections support bidirectional frames and live session streaming.

## Frame Shape and All Legal Route Names

Every wire message is:

```json
{
  "kind": "call",
  "name": "sessions",
  "payload": {}
}
```

`payload` is always a JSON object (empty `{}` allowed).

Five `kind`s and their legal `name`s:
1. `call` (read-only): `init`, `blocks`, `meta`, `usage`, `todo`, `memo`, `children`, `config`, `pools`, `sessions`
2. `post` (write): `init` (defaults `profile` to adapter name, falling back to `default`), `meta` (`name` dispatches `name`/`cwd`/`switch`/`effort`/`rewind`), `delete`, `memo`, `default_model`, `interrupt`, `audit`, `mailbox`
3. `subscribe` (turn/stream): `watch`, `submit`, `compact`
4. `host` (bridge-managed keepalive): `attach` (`session`), `release` (`session`), `list`
5. `local` (host helpers): `list`, `git`, `title`

Errors return JSON with an `error` object (`{"error": {"kind", "key", "args"}}` from server or `{"error": {"code", "message"}}` from bridge). Per-route fields live in `src/server/api/{call,post,subscribe}/<name>.rs`.

## `adapters.yml` Schema (`<config_dir>/adapters.yml`)

Parsed with `#[serde(deny_unknown_fields)]`: unknown keys or an empty `adapters` map refuse bridge startup.

Top-level keys:
- `port` (`u16`, optional, default `8737`)
- `adapters` (`map`, required, non-empty)

Per-adapter keys (kebab-case):
- `local-only` (`bool`, default `false`): allow loopback peers only, even under `--lan`.
- `thinking` (`bool`, default `true`): forward thinking stream frames.
- `tools` (`bool`, default `true`): forward tool stream frames.
- `chunk` (`usize`, default `0`): max characters per text frame (`0` = unlimited).
- `command` (`string`, optional): subprocess managed alongside the bridge lifecycle.
- `forbid` (`list[string]`, default `[]`): rules formatted as `kind` or `kind/name`, where `kind` is one of `call`, `post`, `subscribe`.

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
