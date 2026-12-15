# loop

One loop owns every session: it books sessions, delivers turns, moves mailboxes and settles each turn into rows. It does not talk to a model host on its own, run a tool on its own, or write SQL; it asks the request half for a lap, hands one batch to the tool layer, and consumes the rows storage returns.

## 1. Design intent

1. One session owns its state: every lock is per session, and a batch runs against the environment the session built when it was booked, so no process-global current session exists.
2. Every turn settles: any exit from the lap loop returns to the caller, which flushes what the dead lap produced and writes the settlement, so a front end hears exactly one close per turn it opened.
3. Each boundary belongs to the other side: request types are declared with the request half and tool types with the tool half, and the loop re-exports both while importing neither private shape.
4. A job is the loop's and its description is the tool's: a tool names what to run and holds a port, while everything with a lifetime — threads, clocks, output files, cancellation — belongs here.

## 2. A turn and a stop

1. A session is idle or busy: a delivery opens a turn, a busy session refuses another, and nothing is queued behind it.
2. A turn ends when the user stops it, or when the model asks for no tools and both message boxes are empty; a result that asks for the round's end settles the turn as finished, not as an interruption.
3. A stop raises one signal for the session, runs the actions the running call registered and shuts the session's connection, so a blocked read ends at once and an idle session hears nothing.
4. A stopped turn settles as interrupted, never as broken, and every call the reply had begun is answered: one already running keeps what it produced, one the stop kept from running says so, and only a call after a result that ended the round is left unnamed.

## 3. Children and known limits

1. A child ends only by submitting: a round that ends without a submission is nudged three times at most, then its job is settled as failed.
2. A child has its own archive and model, both settled when the effect lands, and its baseline never touches its parent's.
3. Same-batch calls that have not landed are invisible to the reads a tool makes.
4. A compaction is a turn mode: it opens empty and lands whole, so a failed compaction leaves the history exactly as it found it.
