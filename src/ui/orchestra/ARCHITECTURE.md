# orchestra — architecture

## Dependency boundary

1. Upstream is the shared conversation layer and the IPC endpoint only: the orchestrator opens a conversation per role and runs a turn or a probe against it, never reaching into transport, server, database or agent loop.
2. Below it, children lean only on the configuration schema, the pure core and the shared record types, never sideways into each other's internals; the core itself performs no IO, opening no conversation, spawning no process and touching no filesystem, merely filling in-memory records for the driver to persist.
3. Forbidden: a child reaching up past the orchestrator, and the core reaching out to the runtime or the browser viewer.

## Internal roles

1. The loader compiles raw configuration into one validated experiment and its expanded parameter branches; it is the only part that reads configuration.
2. The core is pure: it holds roles, circles, the acquaintance graph, inboxes and a seeded random stream, and alone decides who wakes, what each inbox accumulates, and how a settled reply rewrites state.
3. The parser is the single authority that turns a raw reply into structured lines, so settlement, the judge and the viewer all consume those lines instead of re-splitting text.
4. The runtime carries all IO: it drives short-lived role conversations, runs the external judge process, and hands out permits from one pool shared across every branch.
5. The viewer is a read-and-ask surface: it streams ticks, events and probes to a browser and blocks for a human turn, but never decides what a tick does.

## Control flow of a tick

1. The entry driver stands up every branch on its own thread, seeds each role with its opening introductions, then steps one tick at a time through scheduled narration, wake selection, concurrent inference, settlement, judging, recording and probing.
2. Within a tick the core first hands out snapshots, the runtime drives inference on them, the core settles the parsed replies back into inboxes and state, and the judge may then move circles, inject speech or force the next wake.
3. The driver ends a branch on the last tick, on a judge stop, or, with no judge, when every inbox is empty and no narration is left to fire.
