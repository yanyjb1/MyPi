# bridge API

Everything a front end may say through the door, and everything it hears back. The door itself
carries frames unchanged; the names below are the server's, and this file is the copy a person
writing an adapter reads. `src/server/api/README.md` is where they are designed — when the two
disagree, that one is right.

## 1. The door

One port, one address, no path. The method says what is being asked for.

1. `GET /<file>` asks for one file of the webui directory; `/` is the page.
2. `POST /` asks for one frame, and answers with it.

A `POST` names itself in the `X-Bridge-Adapter` head. The name must be an adapter in
`adapters.yml`; anything else is refused with `403`. The body is one frame:

```json
{"kind": "call", "name": "init", "payload": {"session": 3}}
```

`payload` is always an object, possibly empty. There are four kinds a front end may send:

1. `call` reads and changes nothing; the answer is the read's payload.
2. `post` writes; the answer is `{}`, or the write's own answer.
3. `subscribe` asks for a stream or opens a turn; the answer is a stream, or the turn's reply.
4. `local` is the door's own look at this machine: one directory's names, and never anything else.
5. `host` is the door's own keeping of a session: it hands one over, takes it back, or lists what it
   keeps. Neither of the last two ever reaches the server.

Nothing is remembered between requests. A front end that wants to know the answer to a question
sends it again.

## 2. Following a conversation

`subscribe` / `watch` with a `session` does not answer with a reply: it turns the connection into
that conversation's stream, one frame per line, and keeps it open until the peer leaves.

```
data: {"kind":"stream","name":"submit","payload":{...}}
```

Three things follow, and they matter more than they look.

1. **A held session lives while somebody follows it, or while the door keeps it.** The server keeps a
   session's runtime — its round, its connection, its jobs, its browser tabs — only while a connection
   follows it, or while the door holds it under `host` / `attach`. A session neither followed nor
   held is released.
2. **A conversation has one writer at a time.** Whoever opens a turn owns it; another front end's
   write answers `writer_required`. A session whose last watcher left keeps its turn but loses its
   name, so the next front end to write claims it.
3. **A connection follows one conversation.** `watch` switches which; `watch` with `session: null`
   stops following. Following a session the door was keeping takes it back from the door: a watcher
   is reason enough for it to live.

A front end that hands a session over is told nothing when its round ends. It asks instead, and
`host` / `list` answers whether each kept session is running right now.

## 3. What the stream carries

A frame's `name` says what it is, and its `payload` says what it carries:

1. `notice` carries `session` and `text`: one line the server has to say.
2. `signal` carries the write's own fields, plus `signal` naming it.
3. The name that opened the turn — `submit`, `mailbox`, `wake`, `compact` — carries `session`,
   `turn`, `kind`, and the piece.
4. The same name carries `session`, `turn`, `ranges`, `compact` and `closed` when a structure receipt
   goes out.

The last is the receipt. `closed: true` is the one that says the round ended; `closed: false` names a
batch of a round still running, whose rows are already stored, so a front end asking for its ranges is
asking for what storage holds. A round a front end missed the beginning of is given whatever of it the
server has not stored yet the moment it starts following, so a front end reads the round whole: the
batches that were stored from the conversation's own blocks, the tail that has not landed from the
stream.

`kind` in a live piece is one of:

1. `text` is the assistant's words; blocks of it add up to one block.
2. `thinking` is the model's reasoning, when the model exposes it.
3. `arguments` is one tool call's arguments, as they are written.
4. `boundary` says a block just ended — nothing follows it in that block.
5. `tool_start` carries `call_id`, `name`, `args`, `intent`.
6. `tool_progress` carries `call_id` and `text`.
7. `tool_end` carries `call_id`, `ok` (one outcome per item), `result`, `memo`, `duration_ms`,
   `truncated`.
8. `wake` is a job's reminder, which keeps a block of its own.

A tool's name arrives on `tool_start` and nowhere else; pair it with `tool_end` by `call_id`.
`text` is the unit that opens and closes: `boundary` ends it, so a block of prose never spans one.

Signals name a write that landed or a live turn/approval moment: `signal: "model"` with the address,
`"cwd"` with the path, `"name"`, `"effort"`, `"rewind"` with `session`/`turn`/`block`, `"user"` and
`"mailbox"` with the opening words, `"compact"` with `turn` when another front end opens a compaction,
and `"audit"` / `"audit_done"` for tool approvals. Turn-opening signals and approval signals are kept
in the session buffer so late joiners catch up; metadata signals (`"model"`, `"cwd"`, `"name"`,
`"effort"`, `"rewind"`) are only sent live to current watchers. A signal from a write or turn opening
skips the front end that issued it; live output, notices, approvals and the receipt go to everyone
watching.

`"user"` and `"mailbox"` carry `prefix` and `suffix` as well, when the line had any: what a front end
sent, plus whatever the server composed into the lead, so a front end that composed none of it still
shows what the model heard. The front end that wrote the line is the one exception — the stream skips
it, and its own copy of `"user"` is not sent at all while its own copy of `"mailbox"` carries no words
but does carry the `prefix` and `suffix` its block is still missing. A compaction's start reaches the
other watchers as `"compact"`, so they can mark the round live; the front end that asked is answered
by the `compact` reply instead.

## 4. Reads

1. `init` takes `session` and answers `structure` (each round's `turn`, `ranges`, `compact`),
   `blocks` (the newest 32 whole rows), `todo` and `effort`.
2. `blocks` takes `session` and `ranges` (`[[lo, hi]]`) and answers `session` and `blocks`.
3. `meta` takes `session` and answers the session row.
4. `usage` takes `session` and answers the bill: tokens, `cache_hit_rate`, `cny`, `usd`, `context`,
   `estimated`, `baseline_prompt`, `groups`, and the subagents' `subagent_price`,
   `subagent_groups`.
5. `todo` takes `session` and answers `[{"text", "done"}]`.
6. `memo` takes `session`, `op`, `scope` and `name`, and answers `names`, `content` or `history`, by
   `op`.
7. `children` takes `session` and answers `session` and `rows`: each child's `id`, `name`, `cwd`,
   `anchor`, `rounds`, `bytes`, `last_ts`, `first_user`, `running`.
8. `config` takes `key` and answers the value; `models.model.<address>` answers that whole entry.
9. `pools` takes `cwd` and `session`, both optional, and answers `models` and `profiles`.
10. `sessions` takes `under`, an optional directory, and answers `rows`, newest first.

A `sessions` row carries the session's own columns plus `first_user`, `bytes`, `last_ts` and
`memos`. A `pools` model carries `provider`, `id`, `address`, `name`, `context_window`,
`max_output_tokens`, `currency`.

## 5. Writes

1. `init` takes `cwd`, `name`, `model`, `profile`, `effort` and `fallback`, and answers `{"session"}`, plus `cwd` when `fallback` moved the directory. A `profile` left out is the adapter's own name, stamped on by the door; an `init` the server refuses is asked once more without it.
2. `delete` takes `session` and answers `{}`; that session's stream closes.
3. `memo` takes `session`, `op`, `scope`, `name` and `content`, and answers `{}`.
4. `default_model` takes `model` and answers `{}`.
5. `interrupt` takes `session` and answers `{}`.
6. `mailbox` takes `session`, `text`, `prefix`, `suffix` and an optional `prepare`, and answers `{}`.
7. `meta` takes `name` and `content`, and answers `{}`; the result is a signal on the stream.

`init` without `fallback` takes the directory as given and refuses one that does not exist: the
user picked it. With `fallback`, the front end only carried the path over from where it started,
and a directory the session may not stand in is replaced by the temp directory.

`mailbox` is a conversation's one waiting message. `text` writes it whole over what was there; an
empty `text` with a `prefix` or `suffix` still writes; neither clears it. The loop takes it at its
next blocking point and opens a turn named `mailbox`.

`meta` is the one nested write: its `name` picks which field changes, its `content` holds that
write's arguments. Each of its five names takes `session` and one more field, and comes back as a
signal:

1. `name` takes `name`; the signal is `{"signal": "name", "name"}`.
2. `cwd` takes `path`; the signal is `{"signal": "cwd", "cwd"}`.
3. `switch` takes `model`; the signal is `{"signal": "model", "model"}`.
4. `effort` takes `effort`; the signal is `{"signal": "effort", "effort"}`.
5. `rewind` takes `turn` and `block`; the signal is
   `{"signal": "rewind", "session", "turn", "block"}`.

`model` is `{"provider", "model"}` everywhere it appears.

## 6. Opening a turn

1. `submit` takes `session`, `text`, `prefix`, `suffix`, an optional `prepare` and an optional
   `effort`, and answers `turn`, plus `prefix` and `suffix` when the line carried any. The `effort` is
   the rung this turn runs with, landing on the session's config before the turn opens, so a resumed
   session that only changed its rung keeps it.
2. `compact` takes `session`, `retention` (`{"chars"}` or `{"blocks"}`) and `focus`, and answers
   `turn`.

Both answer `busy` when the conversation is already in a turn. Nothing is queued here: a message
that must wait goes to `mailbox` instead. A child session takes no messages and answers
`child_message`.

`prefix` and `suffix` are carried in front of and behind the user's words. They are how a front end
tells the model what it cannot otherwise know — a chat has no clock.

`prepare` asks for the workspace preparation — its directory, the document that governs it and what
that document declares, and a manifest when there is one — to become part of that lead, in front of
the `prefix` the front end sent. A skill's body, when the ask names one, goes in front of the
preparation. The server reads it, so no front end reads the workspace for itself; with
`config.server.agent.loop.autoPrepare` set, the server applies it on its own to a session's first
message and to its first after a compaction, and only there. The `prefix` a reply or a signal echoes
is the whole composed lead, so a front end never has to reproduce it.

## 7. The door's own frames

`local` / `list` takes `path` and `cwd`, and answers `{"dir", "entries": [{"name", "dir"}]}`. `path`
is a half-typed directory: its own head is resolved against `cwd`, `~` is home, and one name per
entry comes back with a flag saying whether it is a directory.

`local` / `title` takes `urls`, a list of addresses, and answers `{"titles": {"<url>": "<title>"}}`.
Only the addresses that named themselves are in it: a page that answered a status, a challenge, or
no `<title>` at all is left out, and the front end speaks for that address in its own words. The
door reads them, because a page may not read another site's head.

`host` / `attach` takes `session` and answers `{}`: from then on the door keeps that session booked
whether or not anything follows it. `host` / `release` takes `session` and answers `{}`, giving it
back. `host` / `list` takes nothing and answers `{"sessions": [{"session", "turn"}, ...]}` — every
session kept, and whether a round is running in it now, which is how a front end learns a round
ended without being told.

Neither frame reaches the server.

## 8. Errors

A refusal answers with the request's own `kind` and `name`, and this payload:

```json
{"error": {"kind": "error", "key": "payload_key_missing", "args": {"key": "session"}}}
```

A refusal the door itself made carries `code` and `message` instead, with an HTTP status:

```json
{"error": {"code": "unknown_adapter", "message": "no adapter of that name in adapters.yml"}}
```

A server error may carry `text` in place of `key`, which is a line meant to be shown as it stands.
Keyed ones are meant to be read, not shown: `key` says what happened and `args` says about what.

## 9. Filtering, per adapter

`adapters.yml` decides what each adapter is fed: `thinking` and `tools` switch whole categories
off, and `chunk` cuts one `text` piece to a length. Only categories are separated. Whether a tool
call is paired with its result, and how the words are laid out, is the receiver's business.

## 10. Keeping this file true

Four things here have a single owner elsewhere, and a change to one is a change to this file:

1. The five kinds, and `local` and `host` among them — `http/rpc.rs`'s list, and the door's own
   branches in `http/serve.rs`, `http/local.rs` and `http/host.rs`.
2. The name tables in §4, §5, §6 and §7 — `src/server/api/route.rs`.
3. The live `kind`s in §3 — the relay's payloads, and `adapter/events.rs`'s two lists.
4. The receipt — the frame carrying `ranges` and `closed`, which `manager/held.rs` also reads to
   know a round went on or ended.

What a `prepare` expands to, and when the configuration asks for it unasked, is
`src/server/api/subscribe/prepare.rs`.