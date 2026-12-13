# splice — architecture

## Dependency boundaries

1. The tool owns a call's face alone: it declares the parameters and hands the call to the batch's file transaction, which takes the snapshot, lands the file and draws the answer; no range is written here.
2. The range role may ask the language layer what a piece is and whether a text parses, and it may not re-derive a syntax or a piece boundary of its own.
3. The batch transaction asks the range role how one range reads, which ranges collide, how a merged text is spliced and where a landed range now stands; the collision rule is the range's, not the transaction's.
4. It may not open the database, read a configuration file, or write a session row. The authorisation it keeps is a stamp the read side left, and a file it was not shown in this conversation is unauthorized.

## Internal roles

1. **The call's face** owns the parameters and nothing else: it names the tool, its arguments and its summary, and delegates the whole landing.
2. **The reading** owns one item: its snapshot coordinates, the anchors it lands on, the macros it fills, the lines it cuts out of its own file and the ones it takes from another.
3. **The parser** is a judge and never a layout: it reads the merged text once, and when it refuses, it names the blocks it blames so only those are left out.
4. **The receipt** owns the answer: the verdict line, one block per range, the word a refused range carries, and the segment memo the front end draws.

## Flow

1. A call arrives, and the batch transaction has already read every item of it against its file's snapshot, with every macro filled.
2. The transaction judges the ranges against the ranges already accepted, splices the survivors, and the parser sees the merged text once.
3. What survived is written atomically, and every call of the batch naming that file is answered from the one result; the licence is stamped again only when the whole landing was clean.

## Must stay in step

1. The anchor rule and the tool's own schema: a bare line number names a blank line and nothing else, and both ends of a range read the same way.
2. The parser's blame and the answer's rows: a block left out is named by the same position the call's edits hold.
3. The clean state and the verdict: the authorisation is granted on a clean verdict alone, so the two must agree.
4. The `!ERROR:` and `!WARN` markers and both front ends: the level rides in the marker, never in the words after it.
