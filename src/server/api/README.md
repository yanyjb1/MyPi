# api

The backend's only front-facing surface: it turns a front end's frames into named reads and writes and streams one session's frames back. It moves rows and frames and never interprets what a block means; storage owns the rows, the loop owns a round, and config owns the files.

## 1. Responsibility boundary

1. It owns the connection table, the one stream per session, and the mapping from a frame's kind and name to a single read or write.
2. It brokers a running tool's approval request to whichever front end is watching the session and holds the session, project and global allowlists that answer it.
3. It reads only through storage's borrowed reader and writes only through storage's writer, answering with values the loop and config already hold; it parses no file, keeps no SQL, decodes no column, and renders nothing.

## 2. Design intent

1. The api is a postman: it decodes a frame, names the write or read, and encodes an answer that echoes the request's kind and name so a front end matches it without a counter, while blocks, rounds, archives and tool results belong to the other halves and pass through untouched.
2. One stream per session, not per connection: several front ends may follow one session and share its turn, and a buffer lets a late one join mid-turn.
3. The writer is a turn, not a role: it exists while a turn runs, and the name on it keeps two front ends off one session, so a session nobody watches carries no name and the next to write claims it.
4. A booking follows the watchers: the loop keeps a session's runtime only while a connection follows it, the last watcher leaving unbooks it, and the next message books it again from its own rows.
5. The archive is written once: a session's system prompt and tool manuals are fixed when it opens, and a later model switch changes the model, not the identity.

## 3. Deliberate non-goals and known limits

1. It never queues a message; a front end that wants a sentence to wait writes it to the session's one pending mailbox instead, which the loop takes at a blocking point.
2. An approval request waits for a watching front end; a session nobody follows is not asked, and a stopped turn abandons its pending request.
3. Config is a startup snapshot; no request re-reads the files, because the loop, the tool layer and the limits are built once.
