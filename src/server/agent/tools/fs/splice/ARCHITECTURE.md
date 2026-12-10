# splice — architecture

## Dependency boundaries

1. This tool may reach the file it edits only through the workspace's licensed zones and its per-path write lock; it never writes outside them and never writes without holding the lock across the whole of one merged batch.
2. It may ask the language layer what a piece is, whether a text parses, and what the checker said; it may not re-derive a syntax or a piece boundary of its own.
3. It may hand its written lines to the batch's audit and receive the diagnostics that hit them; the audit's placement rule is not its own.
4. It may not open the database, read a configuration file, or write a session row. The authorisation it keeps is a stamp the read side left, and a file it was not shown in this conversation is unauthorized.

## Internal roles

1. **The tool's face** owns the call: it resolves the path, gathers every call of the batch that names the same file, takes the snapshot once, writes once, and answers each call from the one merged result.
2. **The range** owns one edit: its snapshot coordinates, the anchor it lands on, the macros it fills, the ranges it cuts, and the overlap rule that decides which of two ranges loses.
3. **The parser** is a judge and never a layout: it reads the merged text once, and when it refuses, it names the blocks it blames so only those are left out.
4. **The receipt** owns the answer: the verdict line, one block per range, the word a refused range carries, and the segment memo the front end draws.
5. **The authorisation** is granted only by a clean verdict, so a call that left anything out revokes it and the model's way back is one read.

## Flow

1. A call arrives, the file is resolved and the batch's other calls on it are gathered; the licence is read before the write lock is taken.
2. Inside the lock the snapshot is read, every range is judged against the ranges already accepted, the macros are filled once, and the parser sees the merged text.
3. What survived is written atomically and the snapshot is dropped; a stopped turn writes nothing and leaves the file exactly as it stood.
4. Every call of the batch is answered from that one result, in call order, and the licence is stamped again only when the whole landing was clean.

## Must stay in step

1. The anchor rule and the tool's own schema: a bare line number names a blank line and nothing else, and both ends of a range read the same way.
2. The parser's blame and the answer's rows: a block left out is named by the same position the call's edits hold.
3. The clean state and the verdict: the authorisation is granted on a clean verdict alone, so the two must agree.
4. The `!ERROR:` and `!WARN` markers and both front ends: the level rides in the marker, never in the words after it.
