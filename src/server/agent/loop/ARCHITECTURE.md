# loop — architecture

## Dependency boundaries

1. The loop owns sessions, turns, mailboxes, job lifetimes and row writes. It reaches storage only through the writer and reader it was built with, and it never writes SQL.
2. It asks the request half for a lap, a results batch or a compaction, and hands one batch of calls to the tool layer. Neither half reaches back: the loop implements the ports they declare and imports neither private shape.
3. It may not open a model connection of its own; each session's connection belongs to its handle, and the loop only raises the stop that ends it.
4. The live line is the request half's vocabulary. The loop adds tool events to it and invents no shape of its own.
5. The api is the only caller from outside: it books, delivers, interrupts, drops, forgets, changes, writes a letter and clears one.

## Internal roles

1. **The session handle** holds one session's state: its two configs, its working-directory handle, its mailbox, its cached transcript, its stop signal and its flags. Every lock is per session, so no process-global current session exists.
2. **The turn cycle** runs laps: it takes both mailboxes at every blocking point, asks for a lap, hands the calls to the tool layer, hands the results back, appends what landed and settles the turn. A lap that dies returns here, which flushes what it produced and settles before the error goes up.
3. **The row writer** turns a turn's blocks, effects, artifacts, opening and settlement into one submission, so an effect's anchor is a row index in the same commit. A lap's request blocks for calls that never answered are dropped before that commit.
4. **The transcript** is the read side and the session's cache: read when the session opens, appended as blocks land, read again after a rewind or a compaction.
5. **The job scheduler** owns everything with a lifetime — a per-session service, a concurrency pool, a clock, one output file per run, and a wake that opens a turn. A tool describes a job and holds a port; the loop creates, cancels and runs it.
6. **The sub-session runner** books a child, waits for its turn, reads its submission and drops it, reporting the answer path in the wake.

## A stop, across the roles

1. One stop signal belongs to the session, and its handle raises it. The actions a running call registered run at once, and the session's connection shuts, so a blocked read ends rather than waiting for the host.
2. An idle session hears nothing, and a stop on a session with no turn is a no-op that leaves the flag for the next turn to open.
3. The turn cycle settles a stopped turn as interrupted, never as broken: no notice, no retry, no error text.
4. Every call the reply had begun is answered by the tool layer, so the turn's record and what the front end heard agree; a call after a result that ended the round is left unnamed, and its request block is dropped before the commit.
5. A cancelled job and a stopped turn are different things: a job's cancellation settles the job, while a stop settles the turn the tool was running in.

## Must stay in step

1. The stop signal and its holders — the session handle, each job's cancellation and the environment a tool is handed — which are one type with one flag and no second way to say stopped.
2. The ports the loop implements and the halves that declare them: a new port is a trait there and a field filled here.
3. A result that asks for the round's end and the turn's settlement: the round ends as finished rather than as an interruption.
4. The child's rows and the effect that created it: the archive, the session row and the result block land in one submission, and only after it does the child's job start.
