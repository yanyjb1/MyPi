# transaction

One batch's file transaction: the overwrite, line-splice, edit, copy and cut calls of a batch become one plan over the files they touch, each file lands once, and each call is answered from its own record. The writing tools hand it a call and read back an answer; it owns no parameter and no prose.

## 1. Design intent

1. The batch, not the call, is the unit of landing: a file named by several calls is snapshotted once and written once, so no call sees a half-applied batch and no line number drifts between two calls of one message.
2. Every snapshot is taken before anything lands, so a macro, an anchor and a later call all read the same text.
3. A macro reads a snapshot, never the disk, so a line a macro copies or cuts is one the user was already shown; a file nobody read refuses every macro that names it.
4. A file that gave up lines lands after the file that took them, because a cut's source is the target's evidence; a cut out of another file is reported in the answer of the call that asked for it.

## 2. Boundaries

1. The whole file is the last word: when two calls overwrite the same file, the later text wins, nothing else lands on that file, and every earlier call is answered as having landed nothing.
2. A targeted edit needs the file already read: its licence and the disk must still agree with the read snapshot, or it is refused rather than overwritten.
3. A whole-file overwrite is the model's deliberate replacement and is held to neither rule: it stands on the text it sends, needing no prior read and refused by no drift.
4. A file's landing is all or nothing: a refused file reports its one reason and none of its changes lands.
5. Nothing is written by a stopped turn, and a file that already landed stands and waits for the batch's audit.
