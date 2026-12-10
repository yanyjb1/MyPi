# fs — architecture

## Dependency boundaries

1. Every tool in this region talks to the language registry for structure, and none names a language directly; a new language is one knowledge file and one registry entry.
2. The editing and writing tools reach the user's files only through the workspace's licensed zones and the per-path write lock, and nothing here writes outside them.
3. The tools hand their reports to one shared audit and one commit; the audit runs one check per unit after the batch's last write and the commit follows only a passed check.
4. The session's ledger holds whether git tracked each file and whether it already carried the user's own change, and the commit reads it to name its paths and keep that work out.

## Internal roles

1. **The tools** own each call's face: its parameters, its read authorisation and its answer, and they share the language registry, the mask and the report skeleton.
2. **The audit** owns the batch's verdict: one check per unit and any declared test, after the last write, and where each fault lands.
3. **The commit** owns the history step: the changed files set in their own language's style, the user's own work kept out, and the survivors handed to git by path.
4. **The process gate** owns every external program: one child that leads its own group, and a turn's stop killing the whole tree.
5. **The change context** owns one line-addressed change: the piece around it, its coordinates and its one-line receipt.

## Flow

1. A tool resolves its call and, when it writes, joins the batch's audit; the layout runs before the check.
2. After the batch's last write the audit runs once, and if the batch asked for a commit and the check passed, the commit sets and records the files.
3. A stopped turn runs nothing further; a write that already landed stands and waits for the audit.

## Must stay in step

1. The commit runs after the check, never before, and the layout before the check, so no failing batch enters the history and no check names a stale line.
2. Every tool prints through the one mask and shares the one report skeleton, so a report reads the same whichever tool drew it.
