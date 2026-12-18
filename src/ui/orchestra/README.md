# orchestra

A front end that conducts a multi-role, round-based experiment from a declarative spec: it expands parameter matrices, manages short-lived per-role sessions under one global concurrency budget, lets a required external judge drive the round loop through a fixed built-in RPC surface, runs round-scheduled and judge-invoked probes, persists resumable checkpoints, reports the run's total cost, and optionally serves a decoupled browser observer. It owns only this mechanical execution and persistence, and never embeds domain social rules or touches transport, server, database, or the agent loop.

## Design intent

1. Roles are stateless between turns: a role's backend conversation is opened for its turn and dropped, sharing one global concurrency budget across all branches.
2. The engine owns only the round counter, spec expansion, session lifecycle, built-in functions, probes, and checkpoint/log persistence; all social rules and phase transitions live in the external judge.
3. Failures never taint context or waste work: a failed turn rewinds to before its user message, tags the abandoned session, and retries from the clean branch while preserving prefix cache; exhausted retries or judge errors pause to a checkpoint that resumes without re-running completed inference or probes.
4. A probe forks, never taints: whether round-scheduled or invoked dynamically by the judge, it asks on the live conversation and immediately rewinds, keeping the probe fork as a stored branch while the clean line continues.

## Deliberate limits

1. The judge is required and external: the engine never forwards speech between roles, never interprets turn semantics, and never lets the spec define custom functions.
2. Only a fixed built-in RPC surface is allowed; probing is a judge-invokable primitive, not an extension point.
3. Human-takeover roles are supported only in single-branch experiments started with the browser observer, a condition the engine enforces at startup.
