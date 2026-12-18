#!/usr/bin/env python3
# Entry point: stdin/stdout state-machine loop for the conduct harness, with --resume via checkpoint state.

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from core.state import init_state
from flow.engine import step


def _env_seed() -> int:
    raw = os.environ.get("MYPI_SEED", "")
    try:
        return int(raw) % (2**31 - 1) if raw else 202618
    except ValueError:
        return 202618


def _seed_from_params(params) -> int | None:
    if not isinstance(params, dict):
        return None
    raw = params.get("seed")
    if raw is None:
        return None
    try:
        return int(raw) % (2**31 - 1)
    except (TypeError, ValueError):
        return None


def _enqueue_step(state: dict, replies: dict) -> dict:
    state, wake, events, stop = step(state, replies)
    queue = state.setdefault("_queue", [])
    if state.get("advance_round"):
        split_idx = len(events)
        for i in range(len(events) - 1, -1, -1):
            if events[i].get("kind") == "phase":
                split_idx = i
                break
        for ev in events[:split_idx]:
            queue.append(["log", {"data": ev}])
        queue.append(["next_round", {}])
        for ev in events[split_idx:]:
            queue.append(["log", {"data": ev}])
        state["advance_round"] = False
    else:
        for ev in events:
            queue.append(["log", {"data": ev}])
    if stop:
        queue.append(["stop", {}])
    elif wake:
        queue.append(["wake", wake])
    return state


def _emit_next(state: dict):
    queue = state.setdefault("_queue", [])
    if not queue:
        call, args = "stop", {}
    else:
        call, args = queue.pop(0)
    payload = {"call": call, "args": args, "state": state}
    sys.stdout.write(json.dumps(payload, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def main():
    seed = _env_seed()
    state = None
    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        msg = json.loads(raw)
        ev = msg.get("event")
        if ev == "load":
            loaded = msg.get("state")
            state = loaded if isinstance(loaded, dict) else init_state(seed=seed)
            continue
        if ev == "start":
            override = _seed_from_params(msg.get("params"))
            if override is not None:
                seed = override
            state = init_state(seed=seed)
            state = _enqueue_step(state, {})
            _emit_next(state)
            continue
        if ev == "result":
            if state is None:
                state = init_state(seed=seed)
            if msg.get("call") == "wake":
                replies = (msg.get("result") or {}).get("replies") or {}
                state = _enqueue_step(state, replies)
            _emit_next(state)
            continue
        if ev == "end":
            break


if __name__ == "__main__":
    main()
