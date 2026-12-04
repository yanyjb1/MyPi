# adapters/supervisor

Minimal standard-library Python CLI for driving `mypi --bridge` sessions in the background, keeping prefix cache alive via `host`, polling until a round finishes, and printing the final assistant reply.

## Setup

Ensure `supervisor` is allowed in `~/.config/mypi/adapters.yml`:

```yaml
adapters:
  supervisor:
    local-only: true
```

Global options (must appear before the subcommand):

- `--host` / `MYPI_BRIDGE_HOST` (default `127.0.0.1`)
- `--port` / `MYPI_BRIDGE_PORT` (default `8737`)
- `--adapter` / `MYPI_BRIDGE_ADAPTER` (default `supervisor`)

## Exit codes

- `0`: success.
- `2`: `--timeout` reached while the session is still running. The session remains `host`ed on the bridge (prefix cache stays alive); run `wait <session>` again to keep polling.
- `1`: bridge unreachable, RPC refused, or invalid arguments.

## Commands

### `list`
List all sessions and whether each is `hosted` or `running`.

```sh
python3 adapters/supervisor/app.py list [--json]
```

### `ask` (recommended for driving a round)
Host the session, send a message (`subscribe/submit`, falling back to `post/mailbox` if busy), poll `host/list` every `--interval` seconds (default `2.5`), and print the newest assistant reply when the round finishes.

```sh
python3 adapters/supervisor/app.py ask <session> "your prompt" --timeout 300
python3 adapters/supervisor/app.py ask <session> --text-file /tmp/prompt.txt --timeout 300
cat /tmp/prompt.txt | python3 adapters/supervisor/app.py ask <session> - --timeout 300
```

Options: `--text-file PATH`, `--no-mailbox`, `--interval SEC`, `--timeout SEC` (`0` = no limit), `--release` (unhost when finished).

### `send`
Send a message without waiting by default (pass `--wait` to behave like `ask`).

```sh
python3 adapters/supervisor/app.py send <session> "your prompt"
```

### `wait`
Ensure `<session>` is hosted and poll until the running round finishes, then print the newest assistant reply. Useful after an `ask`/`wait` returned exit code `2`.

```sh
python3 adapters/supervisor/app.py wait <session> [--interval 2.5] [--timeout 300] [--release]
```

### `read`
Read the newest non-empty assistant reply immediately without waiting.

```sh
python3 adapters/supervisor/app.py read <session>
```

### `usage`
Show current context tokens, model context window, usage percentage (prints `[WARN >=20%]` at `>= 20%`), total tokens, and cost.

```sh
python3 adapters/supervisor/app.py usage <session> [--json]
```

### `compact`
Compact session context. Pass `--wait` to poll until compaction finishes.

```sh
python3 adapters/supervisor/app.py compact <session> [--focus "..."] [--wait] [--interval 2.0] [--timeout 0]
```

### `new`
Create a new session, host it, and optionally send an initial prompt (with `--wait` to block for the first reply).

```sh
python3 adapters/supervisor/app.py new [--cwd PATH] [--model provider:model] [--effort RUNG] [--profile NAME] [--text "..."] [--text-file PATH] [--wait] [--interval 2.5] [--timeout 0] [--release]
```

### `host` / `release` / `interrupt`
- `host <session>`: attach session to bridge `host` list to keep it alive.
- `release <session>`: release session from bridge `host` list.
- `interrupt <session>`: interrupt the currently running turn.

## Typical supervisor loop

1. `list` to locate the target session ID.
2. `ask <id> "..." --timeout 300` to assign work and wait for the reply.
3. If exit code is `2`, run `wait <id> --timeout 300` to continue polling.
4. After each completed round, run `usage <id>` to check context percentage.
5. When context reaches 20%–30%, run `compact <id> --wait`, then `ask <id> "re-read your memo and continue..." --timeout 300`.
