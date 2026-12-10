# fs

The file tools and the audit, process gate, change context and report skeleton they share; this region reads and writes the user's files and turns a batch of writes into one checked, optionally committed result.

## 1. Design intent

1. One language registry answers every tool, so a new language stays one knowledge file and one registry entry rather than a change in each tool.
2. Reading is the price of changing: the editing tools require a prior read while the writing tool replaces a whole file and needs none, because authorisation is the model's picture of the file, not the tool's.
3. Every written file keeps the line ending it already had, so a write never churns lines it did not touch.
4. A change carries its own context and every report is drawn from one skeleton, so an answer stays small and reads the same whichever tool drew it.
5. Every external program a tool runs goes through one process gate, so a turn's stop kills the whole child tree instead of leaking it.

## 2. Boundaries

1. A batch's check runs once, after its last write, and its commit follows only a passed check, so a batch that fails to compile never enters the history.
2. A deletion needs the file read and the exact text that read saw, so a file the user changed since is theirs again and is not deleted.
