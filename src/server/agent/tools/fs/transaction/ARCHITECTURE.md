# transaction — architecture

## Dependency boundaries

1. It is reached only by the writing tools, each handing one call through the sibling receipt module and receiving one answer; no tool of this region lands a file on its own.
2. It may ask the language layer what a text parses to, and the line-editing role how one range reads and where overlaps settle; it derives neither a syntax nor a range rule of its own.
3. It reaches the user's files only through the workspace's licensed zones and its per-path write lock, and it writes each file once, atomically.
4. It reads the session's read stamps, the session ledger and the stop signal, and it may not open the database, read a configuration file or write a session row.

## Internal roles

1. The plan owns the batch's gathering: every write, splice and edit call resolved, every file it or its macros name snapshotted once, and every call's items placed on its own file.
2. The landing owns one file: every change on it judged in its snapshot's coordinates, the survivors written once, and the outcome recorded so a second request answers from it.
3. The snapshots are the plan seen as a library a macro reads, so a macro's path resolves against the session's own directory exactly as a tool's own path does.
4. Rendering each call's answer, diff memo, and audit slots belongs to the sibling receipt module, and running batch-end checks, tests, and commits belongs to the sibling audit module.

## Flow

1. The batch opens and the plan is built: targets and macro paths resolved, snapshots taken, items read and placed.
2. A call arrives, the whole plan is drained in landable order, and that call is answered from its file's record.
3. Every other call of the batch whose file has landed is answered then and kept for its own turn, so one pass answers the batch.
4. The batch closes and the plan is dropped; a later batch takes its own snapshots and shares nothing with the one before.

## Must stay in step

1. The order of landing and a cut: a source file never lands before the file whose macro it served.
2. The licence and the landing: a clean landing stamps it again, anything left out takes it away, and the model's way back is one read.
3. The plan's file table and every path in it, including the macro paths: one comparison form, or a macro names a file the plan does not hold.
4. The cut and its answer: a cut out of another file is reported in the answer of the call whose macro took the lines, whether or not another call of the batch names that file.
