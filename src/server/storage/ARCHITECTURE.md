# storage architecture

The internal roles and how data and control move between them; the design and its reasoning are in `README.md`.

## 1. Dependency boundaries

1. Callers above reach storage through two doors only: a writer handle for every write, and a shared read pool that lends a reader for every read.
2. No one outside storage opens a database connection, writes SQL or decodes a stored shape; the pool and reader own every query and every decode.
3. Storage calls the platform for the one default path and nothing else; a SQLite binding and a JSON library sit underneath.
4. Storage must not know any front end, the command line, the tools or config files.

## 2. Internal roles

1. The schema owns the database file and its tables and rebuilds on a version mismatch; the shape layer holds every value crossing the boundary — submitted rows, references, blocks, rounds, sessions and the structure a write reports back.
2. The writer owns the read-write connection: a handle hands each submission to a job queue, and one thread owns the connection and applies jobs in order.
3. The write half applies one submission as one transaction, dispatching each row, resolving ids that earlier rows produced, and filling what only it can such as auto-increment keys, a round's interval and byte count, and an archive's hash.
4. The delete half removes rows, rewinds a session's list and exports memos, each ending with the same sweep of whatever a removal left dangling.
5. The read side is a read-only connection lent by the pool; its named accessors decode stored shapes into JSON, while a raw read plan returns column values untouched.

## 3. Flow of control

1. A write: a caller builds a submission of rows and pushes it; the writer thread applies it in one transaction and answers with the ids and the closed round structure.
2. A read: a caller borrows a reader, asks its accessors or a plan, and the connection returns to the pool when the reader drops.
3. A rewind rewrites a round's interval then removes the tail; a delete removes the named rows and whatever only they held; both then sweep.
4. Close shuts the queue: the write log merges into the database and the connection closes, and the pool shuts first so no lent reader keeps the log from merging.
