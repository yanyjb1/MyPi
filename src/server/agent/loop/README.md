# loop

One loop owns every session: it books them, delivers turns, takes the mailboxes and settles each turn into rows. It does not speak to a model host itself, run a tool itself, or write SQL; it asks the request half for a lap, hands one batch to the tool layer, and consumes the rows storage returns.

## 1. Design intent

1. **One session owns its state.** No process-global current session: every lock is per session, and a batch runs against the environment the session built when it was booked.
2. **One write point.** A turn's blocks, the effects their results produced, the artifacts, the turn's opening and its settlement become rows in one submission, so an effect's anchor is a row index in that same commit.
3. **A turn always settles.** Every exit from the lap loop returns to the caller, which flushes what the dead lap produced and writes the settlement, so a front end hears exactly one close per turn it opened and a broken lap keeps only the pieces it already showed.
4. **Each boundary is the other side's.** Request types are declared with the request half and tool types with the tool half; the loop re-exports both and imports neither private shape.
5. **A job is the loop's, its description is the tool's.** A tool names what to run and holds a port; everything with a lifetime — threads, clocks, output files, cancellation — belongs here.

## 2. A turn and a stop

1. A session is idle or busy: a delivery opens a turn, a busy session refuses one, and nothing is queued behind it.
2. The mailbox holds a wake queue and one letter slot, taken at every blocking point; a wake is a fact the loop made, while a letter is the user's and can be taken back.
3. A turn ends when the user stops it, or when the model asks for no tools and both boxes are empty; a result that asks for the round's end settles the turn as finished rather than as an interruption.
4. A stop raises one signal for the session: it runs the actions the running call registered and shuts the session's connection, so a blocked read ends at once, and an idle session hears nothing.
5. A stopped turn settles as interrupted, never as broken, and every call the reply had begun answers: one that was already running keeps what it produced, one the stop kept from running says so, and only a call after a result that ended the round is left unnamed.

## 3. Children

1. A child ends only by submitting: a round that ends without a submission is nudged, three times at most, and then the job is settled as failed.
2. A child has its own archive and its own model, both settled when the effect lands; its baseline never touches its parent's.
3. The thinking effort is memory rather than a row, so it dies with the booking and nothing replayed can resurrect a rung the user has moved away from.

## 4. Known limits

1. Same-batch calls that have not landed are invisible to the reads a tool makes.
2. A compaction is a turn mode: it opens empty and lands whole, so a failed compaction leaves the history exactly as it found it.
