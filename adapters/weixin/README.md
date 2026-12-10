# adapters/weixin

A bot that carries a bridge conversation to Weixin over the iLink long poll. It is a client of the bridge door, never of the server, and is written the same way as the Telegram front end, so another front end could be built alike. It does not own the sessions the door keeps, and it speaks only for its one paired contact.

## Responsibility

1. Turn a session's stream into Weixin messages, one block per message, cutting again only a block longer than one message allows.
2. Pair to the first person who messages it and answer only that contact.
3. Take images and files a phone sends, decrypt them where a session can read them, and name their path back.
4. Host a session on the door so its round survives without a watcher, and poll to notice when it ends.

## Design intent

1. Weixin cannot edit a sent message, so a round is several messages rather than one rewritten one; a block leaves at a boundary, a new call, or once it stops growing.
2. A block is forgotten once sent, and a session has no field for a file, so a file crosses only as words naming its path.
3. Media travels encrypted in both directions; a picture goes out as a picture, anything else as a file.
4. Every line exists in English and Chinese, chosen once from the server's language setting.
5. It depends only on the Python standard library; nothing is installed, and with no token it runs a QR login on the spot.

## Known limits

1. Only images and files are kept; voice and video are answered as words the bot does not keep.
2. Hosted sessions and the draft live only in memory; the token, pairing, backend address and context tokens are remembered on disk.
3. One bot serves one account to one person.
