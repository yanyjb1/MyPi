# transaction

One batch's file transaction: every write and splice of the batch becomes one plan over the files it touches, lands once per file, and is answered per call. It owns no parameter and no prose; the two writing tools hand it a call and read back an answer.

## 1. Design intent

1. The batch, not the call, is the unit of landing: a file named by several calls is snapshotted once and written once, so no call sees a half-applied batch and no line number drifts between two calls of one message.
2. Every snapshot is taken before anything lands, so a macro, an anchor and a later call all read the same text.
3. A macro reads a snapshot, never the disk, so a line a macro copies or cuts is one the user was already shown; a file nobody read refuses every macro that names it.
4. A file that gave up lines lands after the file that took them, because a cut's source is the target's evidence; a cut out of another file is reported in the answer of the call that asked for it.
5. A refusal is local and placed: one item, one range or one file is left out while the rest of the batch lands, and each refusal names where it now stands.

## 2. Boundaries

1. The whole file is the last word: when two calls replace the same file, the later text wins, nothing else lands on that file, and every earlier call is answered as having landed nothing.
2. A file's landing is all or nothing: a file refused whole reports the one reason and none of its changes lands.
3. Authorisation is granted by a clean landing alone, and a file whose snapshot, licence or disk no longer agree is refused rather than overwritten.
4. Nothing is written by a stopped turn, and a file that already landed stands and waits for the batch's audit.
