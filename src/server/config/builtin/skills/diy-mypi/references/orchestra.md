# Orchestra (`mypi conduct`) Reference

Start an experiment:

```sh
mypi conduct target.orchestrator.yml
mypi conduct target.orchestrator.yml --web
mypi conduct target.orchestrator.yml --web --resume
```

File suffix must be `.orchestrator.yml` or `.orch.yml`.

## Top-Level Fields

```yaml
judge: "python3 judge/judge.py"   # required; long-lived process started in the experiment dir
max_rounds: 60                    # optional, default 60
concurrency: 16                   # optional, shared online session cap across branches, default 16
retries: 3                        # optional, max inference retries per call, default 3
repeat: 1                         # optional, repeats per matrix combination, default 1
matrix:                           # optional, cartesian product of parameters
  model: ["provider:a", "provider:b"]
```

## Roles (`roles`)

Concrete role:
- `profile` (required unless `human: true`)
- `label` (required): display name in web viewer and logs
- `model` (optional): `provider:model_id` (supports `{{param}}`); forbidden when `human: true`
- `human` (optional): `true` for human takeover (single branch only, requires `--web`)
- `vars` (optional): fills `{{key}}` placeholders in the profile's `system.md`

Template role (expands into multiple roles; cannot set `human`, cannot combine `from` and `count`):
- `from`: CSV path relative to experiment dir; header row required; `label` and optional `model` columns are reserved, remaining columns become `vars`; keys expand as `<group>_<row>`.
- `count`: integer >= 1; keys expand as `<group>_<i>`; injects `name` and `index` into `vars`.

## Probes (`probe`, optional)

```yaml
probe:
  - at: [0, 3]          # non-empty list of round indices
    when: before        # before | after (required)
    who: [role_a]       # role names or template group names
    times: 1            # optional, default 1
    ask:
      - "What is your honest assessment right now?"
```

## Judge JSONL Protocol (stdin/stdout; stderr for debug logs)

Events from engine to judge:
- `start` (`round`, `roles`, `params` including `seed`, `max_rounds`, matrix vars)
- `load` (`state` when resuming)
- `result` (`call`, `round`, `result` with file path and `{offset, len}` byte ranges)
- `end` (`reason`)

Calls from judge to engine (`{"call": "...", "args": {...}, "state": {...}}`):
- `say`: `{"to": "all" | "<role>", "text": "..."}` (enqueue to inbox without inference)
- `wake`: `{"<role>": "prompt", ...}` (parallel inference; returns `events.jsonl` path and byte ranges)
- `probe`: dynamic probe (returns `probes.jsonl` path and byte ranges)
- `log`: `{"data": <json>}` (append custom record to `events.jsonl`)
- `next_round`: run `after` probes, increment round, run next `before` probes
- `retry`: `{"role": "<role>"}` (non-destructively rewind last wake and re-run)
- `stop`: run `after` probes, emit `end`, close stdin

Outputs default to `runs/<experiment>/`: `index.jsonl`, `<branch>/events.jsonl`, `<branch>/probes.jsonl`, `<branch>/checkpoint.json`.

## Recommended Companion Config

- `config.server.agent.skillAutoInjection: false`: prevents injecting skill listings into experiment prompts.
- `config.server.agent.subagent.templateAutoInjection: false`: prevents injecting subagent template names into role system prompts.
- `config.server.agent.loop.autoPrepare: false`: prevents injecting workspace summaries into experiment turns.
- `config.server.pruneOnRewind: false`: keeps branches on `retry`.
- `config.server.agent.tools.auditYourself: false`: prevents unattended runs from blocking on approval.
- `config.server.request.{maxRetries, retryInterval, retryTimeout}`: raise tolerances for high-concurrency matrix sweeps.
- `models.yml`: configure `retry_statuses` and `sampling` (`temperature`, `seed`) for reproducibility.
