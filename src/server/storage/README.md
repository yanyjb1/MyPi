# storage

The database, its only writer and its only reader. It stores what callers submit and returns rows, and reads no meaning into either; nothing above this layer is known here.

## 1. Responsibility

1. It owns the one database file: every write enters through a single writer, and every read borrows a read-only connection from a shared pool.
2. It persists sessions, rounds and their blocks, request archives, artifacts, memos and aliases, and it removes or rewinds rows on request.
3. It does not decide when a batch is due, what a tool meant, or which rows are current; those are the caller's judgement.

## 2. Design intent and principles

1. One writer: the connection has exactly one owner, so writes queue instead of colliding and readers never fight a write lock.
2. One entry, no exceptions: every write is a row naming a table and its fields, with no per-table or per-tool branch, so storage never learns what a caller meant.
3. Timing belongs to the caller: storage writes only when told to.
4. Ids the caller cannot know are filled here: auto-increment keys and everything derived from them are the writer's business.
5. Blocks are real columns, so reads can filter and aggregate on them instead of decoding opaque blobs.

## 3. Invariants

1. A session's list is the only authority on its context, and its order is the order; a round's index is the only authority on which blocks it holds.
2. One submission is one transaction: its rows land together or not at all.
3. Rows are written once; later changes are their own rows.
4. Reads never walk a chain, clamp or recurse.
5. A schema mismatch rebuilds the database; there is no migration.

## 4. Deliberate non-goals and known limits

1. No config: storage reads no config file and takes no config value.
2. No SQL from callers: a read plan names sheets, columns, conditions, order and limit, never SQL.
3. Versioning is resolved by the caller: which memo or alias version is current is decided on rows the caller already read.
4. Stored shapes leave only through the named accessors; a raw plan returns column values untouched.
