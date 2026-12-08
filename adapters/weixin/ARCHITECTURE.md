# adapters/weixin — architecture

What is here, what each file holds, who calls whom. Current state only.

## Files

1. `app.py` is the loop and the state of the whole bot: `Live` one talked-to session's stream, `App` the pairing, the hosted sessions and the dispatch.
2. `bot.py` is the Weixin iLink API and nothing else: the long poll, text out, the typing ticket, and the encrypted upload and download of media.
3. `media.py` is AES-128-ECB with PKCS#7 padding and the small readers of a media key and an image format; pure Python, so no dependency is added.
4. `bridge.py` is the door: one frame with its answer, and the stream a watched session answers on.
5. `commands.py` is every `/` word; `turn.py` is one round's block and call counts; `attach.py` lands a received picture or file and names its path; `read.py` asks the door for the newest words a session wrote; `show.py` writes a fact for a phone; `words.py` is every line, twice.
6. `login.py` is the QR login: draw a code, poll its status, write the token; `qr.py` is the byte-mode encoder and its terminal drawing.
7. `store.py` is the one file carried between runs; `state.py` is what the process holds and what it remembers.

## What it talks to

- **`bot.Weixin`**: one authenticated client for the iLink backend, holding the poll cursor, how long the server wants the next poll held, and the typing tickets.
- **`bridge.Door`**: one frame with its answer, and `bridge.Feed` the frames of one watched session. The bot is a client of the door, never of the server.
- **The backend**: `getUpdates`, `sendMessage`, `getConfig`/`sendTyping`, `getUploadUrl` and the CDN, `notifyStart`/`notifyStop`.

## Inside

```text
main
 ├── State            ── token, pairing, context tokens from store; hosted and current in memory
 └── App
     ├── Door         ── one frame per call/post/subscribe, one Feed per watched session
     ├── Weixin       ── the long poll and every outbound call
     ├── Outbox       ── one queue, one thread, a refused send retried
     ├── Live         ── one talked-to session's stream, folded into a Turn
     └── watch_hosted ── a poll on host/list: a kept session whose round ended is said once
```

- `App.listen` opens a `Live` for the talked-to session; its stream is what keeps that session alive on the server. `Live.absorb` folds each piece into the `Turn`, and a block leaves as one message when it ends.
- `App.host` hands a session to the door, drops its `Live`, and remembers whether it was mid-round for the first poll to compare against. `App.check` reads `host/list` and says the one round that ended under a hand-over.
- `App.admit` reads one inbound message: it records the context token, pairs the first contact, ignores anything not from the paired contact, and hands the words and any attachment to `App.handle`.
- `Weixin.download` and `Weixin._upload` are the two directions of media, both AES-128-ECB; `attach.receive` lands the decrypted bytes and `App` folds the path into the message the model reads.

## Must stay in sync

1. `bot.py`'s item type numbers and `attach.py`'s `TAKEN` / `OTHERS`: a new item shape the backend sends needs its place on one list or the other.
2. `bridge.py`'s frame names and the door's stream: a piece named here is one the door sends.
3. `store.py`'s keys and the config file `README.md` describes: a renamed key stops reading the remembered token and would need a fresh one.
4. `media.py`'s `padded_size` and `encrypt`: the size sent to `getUploadUrl` is the ciphertext size the encryption actually produces.
