# fs

The file tools and the audit, process gate, batch transaction and report skeleton they share; this region reads and writes the user's files and turns a batch of writes into one checked, optionally committed result.

## 1. Design intent

1. One language registry answers every tool, so a new language stays one knowledge file and one registry entry rather than a change in each tool.
2. Reading is the price of changing: a file that does not exist yet is written freely, while every existing file must have been read in this conversation before a tool may touch it, because authorisation is the model's picture of the file, not the tool's.
3. A macro reads what the conversation has been shown, never the disk, so a batch can neither copy nor move lines out of a file nobody read.
4. Every written file keeps the line ending it already had, and no tool lays out what it wrote, so a write never churns a line it did not touch or moves a number the model is about to use.
5. A change carries its own context and every report is drawn from one skeleton, so an answer stays small and reads the same whichever tool drew it, and every external program a tool runs goes through one process gate, so a turn's stop kills the whole child tree instead of leaking it.

## 2. Boundaries

1. One batch is one file transaction: every write and splice of the batch is planned against one snapshot per file and laid down once per file, never one call at a time.
2. A batch's check runs once, after its last write, and its commit follows only a passed check, so a batch that fails to compile never enters the history.
3. A deletion needs the file read and the exact text that read saw, so a file the user changed since is theirs again and is not deleted.
