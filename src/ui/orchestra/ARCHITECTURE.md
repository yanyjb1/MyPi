# orchestra — architecture

## Dependency boundary

1. Upstream is the shared conversation layer and the IPC endpoint only: the conductor opens a short-lived conversation per role and runs a turn, a rewind, or a probe against it, never reaching into transport, server, database, or the agent loop.
2. Downstream leans only on the shared configuration schema, the record and checkpoint types, the runtime session driver, and the concurrency pool; the browser observer reads on-disk logs and fulfils human input, while the core loop stays decoupled from it and never pushes events to it.
3. Forbidden: embedding domain-specific social rules in the core, allowing custom functions in the spec, or coupling the round loop to the web viewer.

## Internal flow

1. A declarative experiment is validated and expanded into independent branches (parameter matrix × repeat), each with its own seed and round counter.
2. Each branch is an isolated control loop over a required external judge speaking line-based JSON RPC: the loop parses each incoming call into one typed built-in, executes it, and writes the matching result event back to that judge.
3. Execution forks across three concept roles: round-scheduled probes before and after each round, judge-invoked probes, and concurrent role turns, all sharing one global concurrency budget and the same fail-rewind retry discipline.
4. State flows through persistence roles: an append-only event and probe log for observers and post-run tools; a per-branch checkpoint capturing clean session handles, queued messages, opaque judge state, and any call or event still in flight; and a branch index.
5. On exhaustion or judge error the loop stops at a clean checkpoint and surfaces a resume command; on normal completion it prints one run-wide cost bill; the decoupled web observer reads the same logs and supplies human input without entering the loop.
