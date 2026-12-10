# splice

Whole lines replaced by number: many ranges of one file in one call, one snapshot, one write. A range names itself by what it lands on, so a line the model counted wrong is refused instead of written somewhere else.

## 1. Design intent

1. **A line number is useless without an anchor.** A number says where a change starts only while the model's picture of the file is still true; the words the line opens with are the proof it is, and they cost a few bytes instead of a whole block of old text.
2. **One anchor rule for both ends.** Both ends of a range read the same way, so a range is never a number on one side and a quotation on the other.
3. **One rule for overlap.** Every range is judged against the ranges already accepted, whichever call of the batch sent them; the later one loses and the earlier one lands, because a special case per call would make the same mistake refuse different amounts of work.
4. **A refusal is local and placed.** One stale range is dropped while the rest of the batch lands, and where a refused range now stands is arithmetic over the ranges written above it rather than a number carried over from the snapshot.
5. **The parser judges, it does not rewrite.** Whatever the model wrote is what the file holds, because a tool that reformats the model's lines moves every number the model is about to use.

## 2. Boundaries

1. The file is the unit of outcome: the call answers one item, and one refused range fails it, so a card turns red for the whole file.
2. Authorisation is the model's picture of the file, not the tool's: a call that is not a clean landing revokes it at once, and the one way back is to read or grep the file again.
3. Nothing is written by a stopped turn, and a write that already landed stands and waits for the batch's audit.
4. A front end reads the level of a line off its marker rather than off its words, so every fault and every warning opens with its own marker.

## 3. Deliberately not done

- The tool never reformats what it writes, and it never re-lays the file to make a later number true.
- A refusal never takes the call or the batch, only the range that lost.
- The answer carries no numbers past the blocks of a clean landing; a clean call's body is what the model just sent, and the file it can read is the truth.
