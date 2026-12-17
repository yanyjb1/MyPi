# orchestra — architecture

## Dependency boundary

1. Upstream is the shared conversation layer and the IPC endpoint only: the conductor opens a short-lived conversation per role and runs a turn, a rewind, or a probe against it, never reaching into transport, server, database or agent loop.
2. Below it, children lean only on the configuration schema, the shared record/checkpoint types, and the runtime driver; the browser observer never drives orchestration and the core loop never pushes events to the browser.
3. Forbidden: embedding domain-specific social rules (circles, acquaintance graphs, speech syntax) in the Rust core, allowing custom YAML functions, or coupling the round loop to the web viewer.

## Internal roles

1. `spec/`: loads, expands (`matrix` x `repeat`), and validates `.orchestrator.yml` (`judge`, `max_rounds`, `roles`, `probe`).
2. `checkpoint.rs`: persists per-branch resume state (`checkpoint.json`), including `pending_call` progress and `undelivered_event`.
3. `log.rs`: writes append-only `index.jsonl`, `events.jsonl`, and `probes.jsonl`.
4. `runtime/`: drives short-lived IPC sessions (`driver.rs` with fail-rewind + `[FAIL]` tagging), the judge JSON-line RPC channel (`judge.rs`), and the shared concurrency pool (`pool.rs`).
5. `exec.rs`: executes concurrent `wake` turns, fail-rewind retries, human input, and resumable `before`/`after` probes.
6. `run.rs`: orchestrates branch fan-out, judge-driven built-in RPC dispatch, pause/resume checkpointing, and pause reports.
7. `web/`: decoupled local HTTP + SSE observer that tails `events.jsonl` and `probes.jsonl` from disk and implements `HumanInput` for browser human turns.
