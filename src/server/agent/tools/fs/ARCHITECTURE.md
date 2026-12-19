# fs — architecture

## Dependency boundaries

1. It is reached only through the tool table and the batch front door: one call arrives as arguments, one answer leaves per call.
2. Every tool asks the language registry for structure and names no language itself, so the set of supported languages is one place's business.
3. The writing and line-editing tools reach the user's files only through the batch's file transaction; nothing here writes outside the licensed zones.
4. The transaction reads the session's read stamps and the session ledger, and the tools hand their reports to one shared audit and one commit: the audit runs one check per unit after the batch's last write, and the commit follows only a passed check.
5. No tool of this region measures or trims itself, opens the database, reads a configuration file or writes a session row.

## Internal roles

1. The tools own each call's face — its parameters, its read authorisation and its answer; the three writing tools own nothing else and hand the whole landing down.
2. The transaction owns the batch's files: one snapshot per file before anything lands, every call placed on the file it names, one landing per file, and a file that gave up lines landing after the file that took them.
3. The macro expander owns what a macro stands for: a copy or a cut is read out of the batch's own snapshots, so no tool spells a path or a line of another file itself.
4. The receipt module turns each landed file into one call's answer, front-end diff memo, and audit slots; the audit module owns the batch's end: one check per unit and any declared test through the one process gate, and a commit that names the changed paths and keeps the user's own work out.
5. The shared answer is the mask, the report skeleton and the one line-addressed change, so a report reads the same whichever tool drew it.

## Flow

1. A batch opens: every overwrite, splice and edit call is resolved, every file it or its macros names is snapshotted once, and every item is placed on its own file.
2. A call arrives and the batch's files land one by one, each judged in its snapshot's coordinates and written once under its lock.
3. After the batch's last write the audit runs once, and if the batch asked for a commit and the check passed, the commit records the files.
4. A stopped turn runs nothing further; a write that already landed stands and waits for the audit.

## Must stay in step

1. The commit runs after the check, never before, so no failing batch enters the history.
2. The snapshot and the disk: a targeted edit whose file changed between the two is refused rather than overwritten, while a whole-file overwrite stands on its own text and is held to no such rule.
3. The macro's snapshot and what the conversation was shown: a file nobody read refuses every macro that names it.
4. One landing per file and every answer: all answers of a batch are drawn from that one result, so a later call's write is what an earlier call's answer reports.
