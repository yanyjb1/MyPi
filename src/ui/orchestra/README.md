# orchestra

A front end that conducts a multi-role, tick-based experiment (`mypi conduct <name>.orchestrator.yml`): it expands parameter matrices, manages short-lived per-role sessions under a global concurrency pool, delegates state-machine and social rules to an external script, handles fail-rewind retries with checkpoint `--resume`, and optionally serves a decoupled browser observer.

## Design intent

1. Roles are stateless between turns: a role's backend conversation is opened for its turn and dropped, sharing one global concurrency budget across all branches.
2. All social rules and state transitions live in the external script; the engine owns only YAML expansion, static clock narration, session lifecycle, probes, and JSONL persistence.
3. Failures never taint context: a failed turn is rewound to before its user message, the abandoned failed session is tagged `[FAIL]`, and retries or `--resume` run from the clean branch while preserving prefix cache.
4. A probe forks, never taints: it asks on the live conversation and immediately rewinds, keeping the probe fork in storage while the clean branch continues as main line.
5. The browser viewer is completely decoupled from the core loop: it tails `events.jsonl` and `probes.jsonl` from disk over SSE.
