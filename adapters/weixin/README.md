# adapters/weixin

A bot that speaks to the bridge and carries a conversation to Weixin over the iLink long-poll. It is an example written the same way as `adapters/telegram`: it uses nothing but the door's own methods, so another front end could be written the same way.

## What it needs

1. Python 3.8 or newer — standard library only, nothing to install.
2. `mypi --bridge` running — the bot is a client of the door, not of the server.
3. An adapter block in `adapters.yml` — the door refuses a name that file does not carry.
4. A Weixin bot token — `notifyStart` is the first call it makes, and a token the backend refuses ends the process. With no token, the bot scans for one itself (see below).

The token comes from, in order: the config file, `WEIXIN_BOT_TOKEN`, or a `token.txt` beside the script. Finding none, the bot starts a QR login on the spot: it draws a code, a phone scans it, and the token, backend address and pairing are written to the config file. `python3 …/app.py --login` runs that login on its own and leaves. The backend address is the config file's `base` / `cdn`, or `WEIXIN_BASE_URL` / `WEIXIN_CDN_BASE_URL`, and defaults to the public iLink host.

## One account, one contact

The first person to message the bot becomes the paired contact, and only that contact is answered. The pairing is written to the config file and outlives the process. One bot speaks for one Weixin account to one person.

## The files

- `login.py` — the QR login: draw a code, poll its status, and write the token the backend hands back.
- `qr.py` — a small byte-mode QR encoder and its terminal drawing, pure Python so no dependency is added.
- `commands.py` — every `/` word and the wording of its answer.
- `attach.py` — a picture or a file a phone sends, landed in the temp dir, and the line naming its path.
- `turn.py` — one round: the block being written, the calls it made, its receipt.
- `bridge.py` — the door: one frame with its answer, one connection's stream.
- `bot.py` — the Weixin iLink API: the long poll, text out, the typing ticket, and the encrypted upload and download of media.
- `media.py` — AES-128-ECB with PKCS#7, and the small helpers reading a media key and an image format, all pure Python.
- `store.py` — the one file carried between runs: the token, the pairing, the backend address and the per-contact context tokens.
- `state.py` — the bot's own state: those facts read and written, the hosted sessions and the draft in memory.
- `show.py` — how a fact is written for a phone.
- `read.py` — the newest words a session wrote: round by round, ranges asked for.
- `words.py` — every line the bot says, in two languages.
- `pyproject.toml` — metadata only, read by nothing at run time.
- `__main__.py` — the `python -m` entry, from either side of this directory.

## One block is one message

The stream says a piece at a time. The bot sends a block when a `boundary` frame ends it, when the next call opens, when the round's own receipt lands, or when the block has stopped growing for a moment: the bridge does not forward `boundary` to an adapter that switched `thinking` off, so the last of those is what keeps prose from waiting for the end of a round. A block is forgotten once sent, so two blocks are two messages even inside one round, and a long block is the only thing that is ever cut again.

Weixin takes no edit, so a round is several messages rather than one message rewritten. The frame that closes a round is the one carrying `ranges` with `closed: true`.

## Media

A session has no field for a file, so an attachment becomes words: a picture or a file is decrypted and landed in `mypi-weixin/` under the system temp dir, and the message the model reads carries its path. The model then decides how to read it, and may answer with the one-off `--file` mode printed in the notice.

Two kinds are taken: an image and a file. Voice and video are answered as words the bot does not keep. Media travels AES-128-ECB encrypted in both directions; a picture goes out as a picture, anything else as a file.

## Talking and hosting

Only the session being talked to has a stream of the bot's, which is what keeps it booked on the server. `/attach` takes a session back from the door and opens that stream; `/host` hands the session being talked to back to the door, which keeps it booked with nobody watching, and a poll says when its round ends.

Hosted sessions live in memory only: the config file never holds them. A restart forgets what was hosted and leaves the pairing, the token and the context tokens intact.

## The profile

The door opens a session on the profile named after this adapter, the name `adapters.yml` gives it, unless the draft names one through `/profile`. A name no directory answers for opens the default profile instead.

## The language

`words.py` carries every line twice, English and Chinese, and the bot reads `config.ui.lang` from the server once at startup.

## What it remembers

`weixin-bridge.json` holds the token, the paired contact, the backend address and each contact's context token, and nothing else. The context token is what a reply echoes so the backend accepts it, and it survives a restart. Its location follows the bridge's own config root, so `MYPI_CONFIG_DIR` moves both together.

```sh
python -m adapters.weixin        # from the repository root
python -m weixin                 # from inside `adapters/`
python3 adapters/weixin/app.py   # the file itself, either way
```

`--say <words>` sends one line to the paired contact and exits. `--file <path> --text <caption>` sends one file and exits, the caption optional. Both print what they did before leaving, which is how a session learns a file was sent.
