# edit — architecture

## 1. Dependency boundaries

1. It reaches the file it edits only through the workspace's licensed zones and the per-path write lock; it never opens the target itself and never writes outside them.
2. It may ask the language layer what a piece is, and for the coordinates and stains of the text it wrote; it may not re-derive a piece boundary of its own.
3. It hands its written result to the batch's audit and receives the diagnostics that land on the changed lines; where a fault is placed is the audit's rule, not its own.
4. It may not open the database, read a configuration file, or write a session row; the authorisation it keeps is the stamp the read side left, and a file it was not shown in this conversation is unauthorized.

## 2. Internal flow

1. A call resolves its path and reads the licence before taking the write lock; an unread path is refused and its licence revoked at once.
2. Inside the lock the file is read once, its own line ending kept, the quoted run matched to exactly one place, and the new text written atomically; a run seen zero or several times is refused.
3. The written result joins the batch's audit, and the change's coordinates and one-line receipt ride the answer.

## 3. Must stay in step

1. The piece the change context draws and the piece the language reports are one; a change to what counts as a piece reaches both.
2. The receipt's line arithmetic and the write it describes come from the same change; a change to the landing rule moves both together.
3. The licence and the clean write are one: the authorisation is granted only by a clean landing, so a refused call leaves the caller one read away.
4. The line numbers the caller sees and the write that landed are one; a reformat would move every one of them, so the tool never reformats.
