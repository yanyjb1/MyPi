# fs

The file family: the tools that read, search and write the user's files, plus the language registry, semantic core, batch transaction and audit they share. It reads and writes the user's files and turns a batch of writes into one checked, optionally committed result; it owns no session, loop, storage or conversation.

## 1. Design intent

1. Structure is read, not guessed: every structural fact comes from one language registry chosen by a file's suffix, so a new language is one knowledge file and a new tool changes none of it.
2. A targeted change rests on the model's picture: splice and edit need the file already read, its licence and the disk still agreeing with that read, because authorisation is what the conversation was shown, not what the disk holds.
3. A whole-file overwrite is the model's deliberate word: it stands on the text it sends, needing no prior read and refused by no drift, because it replaces everything rather than trusting a snapshot.
4. A macro reads what the conversation was shown, never the disk, so a batch can neither copy nor move lines out of a file nobody read.
5. Every written file keeps its own line ending and is never re-laid-out, a change carries its own context so a report stays small and uniform, and every external program runs through one process gate a stop can kill.

## 2. Boundaries

1. One batch is one file transaction: every overwrite, splice and edit of the batch is planned against one snapshot per file and laid down once per file, never one call at a time.
2. A batch's check runs once, after its last write, and its commit follows only a passed check, so a batch that fails to compile never enters the history.
3. A deletion needs the file read and the exact text that read saw, so a file the user changed since is theirs again and is not deleted.
