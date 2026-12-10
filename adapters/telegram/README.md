# adapters/telegram

A bot that carries a bridge conversation to Telegram. It is a client of the bridge door, never of the server, and uses only the door's own methods so another front end could be built the same way. It does not own the sessions the door keeps, and it speaks only for the account it is paired to.

## Responsibility

1. Turn a session's stream into Telegram messages, one block per message, cutting again only a block longer than one message allows.
2. Pair to one Telegram account and answer only that account's private messages.
3. Take photos and documents a phone sends, land them where a session can read them, and name their path back.
4. Host a session on the door so its round survives without a watcher, and notice when that round ends.

## Design intent

1. A block is forgotten once sent, so two blocks are two messages even within one round.
2. A session outlives its stream: a dropped connection is re-asked with growing patience, and the bot speaks only what followed what it already said.
3. A file reaches a session only as words naming its path, because a session has no field for a file; the model then decides how to read it.
4. Every line exists in English and Chinese, chosen once from the server's language setting.
5. It depends only on the Python standard library; nothing is installed.

## Known limits

1. Only photos and documents are kept; voice, video, audio and stickers are answered as words the bot does not keep.
2. Hosted sessions and the draft live only in memory and die with the process; only the token and the paired account are remembered on disk.
3. The bot is one account to one person; a message from any other account is refused.
