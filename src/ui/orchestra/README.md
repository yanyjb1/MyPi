# orchestra

A front end that conducts a multi-role, round-based experiment (`mypi conduct <name>.orchestrator.yml`): it expands parameter matrices, manages short-lived per-role sessions under a global concurrency pool, lets a required external `judge` drive execution via five built-in RPC functions (`say`, `wake`, `log`, `next_round`, `stop`), runs `before`/`after` round probes, persists resumable checkpoints on inference or judge failures, and optionally serves a decoupled browser observer.

## Design intent

1. Roles are stateless between turns: a role's backend conversation is opened for its turn and dropped, sharing one global concurrency budget across all branches.
2. The engine owns only the round counter, YAML expansion, session lifecycle, built-in functions, probes, and JSONL/checkpoint persistence; all social rules and phase transitions live in the external `judge`.
3. Failures never taint context or waste work: a failed turn rewinds to before its user message, tags the abandoned session `[FAIL]`, and retries from the clean branch; any exhausted retry or judge error pauses cleanly with a `checkpoint.json` so `--resume` continues without re-running completed inference or probes.
4. A probe forks, never taints: it asks on the live conversation and immediately rewinds, keeping the probe fork in storage while the clean branch continues as main line.
5. The browser viewer is completely decoupled from the core loop: it tails `events.jsonl` and `probes.jsonl` from disk over SSE.
