# orchestra

A front end that runs one multi-role, tick-based experiment file: it drives many role conversations through rounds of speech, settlement, judging and probing, and can show a run live in a browser.

## Responsibility

This region owns a tick-based multi-role experiment end to end: expanding one experiment into parallel parameter branches, running each branch as a sequence of rounds where roles speak and their words settle into a shared world, optionally judging each round and probing roles, and recording every event. It does not own the backend, the agent loop or the transport, which it reaches only through one conversation per role, and it does not draw a terminal.

## Design intent

1. Roles are stateless between turns: a role's backend conversation is opened for its turn and dropped, so many roles across many branches share one global concurrency budget instead of staying resident.
2. One experiment fans out into independent branches that share only the concurrency pool and the output tree, kept reproducible by a per-repeat seed.
3. Parsing happens once: a raw reply is turned into structured lines a single time, and settlement, the judge and the browser all read those parsed lines rather than re-reading raw text.
4. A probe forks, never taints: it asks on the live conversation and immediately branches, leaving the original with its probe turns in storage while the clean fork becomes the main line.

## Deliberately not doing

1. No resident sessions and no conversation content kept in memory between ticks; the orchestrator holds only identifiers.
2. No fairness beyond what the experiment declares: an untouched inbox simply waits, never flushed or dropped on the orchestrator's own initiative.
