#!/usr/bin/env python3
"""CLI supervisor adapter for talking to MyPi via `mypi --bridge`."""

import argparse
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path


DEFAULT_HOST = os.environ.get("MYPI_BRIDGE_HOST", "127.0.0.1")
DEFAULT_PORT = int(os.environ.get("MYPI_BRIDGE_PORT", "8737"))
DEFAULT_ADAPTER = os.environ.get("MYPI_BRIDGE_ADAPTER", "supervisor")


class Refused(Exception):
    """Error returned by the bridge door or upstream server."""

    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


class Door:
    """Minimal HTTP client for MyPi bridge RPC frames."""

    def __init__(self, host, port, adapter, timeout=60):
        self.base = f"http://{host}:{port}/"
        self.adapter = adapter
        self.timeout = timeout

    def ask(self, kind, name, payload=None, timeout=None):
        body = json.dumps(
            {"kind": kind, "name": name, "payload": payload or {}},
            ensure_ascii=False,
        ).encode("utf-8")
        req = urllib.request.Request(
            self.base,
            data=body,
            method="POST",
            headers={
                "content-type": "application/json",
                "X-Bridge-Adapter": self.adapter,
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=timeout or self.timeout) as res:
                answer = json.loads(res.read())
        except urllib.error.HTTPError as e:
            raw = _read_error_json(e)
            code, msg = _extract_error(raw, f"http_{e.code}")
            raise Refused(code, msg) from e
        except (urllib.error.URLError, OSError) as e:
            raise Refused("unreachable", f"bridge unreachable at {self.base}: {e}") from e
        except ValueError as e:
            raise Refused("unreadable", "bridge returned invalid JSON") from e

        code, msg = _extract_error(answer, None)
        if code:
            raise Refused(code, msg)
        return answer

    def call(self, name, payload=None):
        return self.ask("call", name, payload)

    def post(self, name, payload=None):
        return self.ask("post", name, payload)

    def subscribe(self, name, payload=None):
        return self.ask("subscribe", name, payload)


def _read_error_json(err):
    try:
        return json.loads(err.read())
    except (OSError, ValueError):
        return {}


def _extract_error(answer, fallback):
    if not isinstance(answer, dict):
        return fallback, str(fallback)
    bad = answer.get("error")
    if not isinstance(bad, dict):
        return fallback, str(fallback)
    code = bad.get("code") or bad.get("key") or fallback
    if bad.get("text"):
        return code, bad["text"]
    args = bad.get("args") or {}
    msg = f"{code} {json.dumps(args, ensure_ascii=False)}" if args else str(code)
    return code, msg


def address_of(meta):
    provider = (meta or {}).get("provider") or ""
    model = (meta or {}).get("model") or ""
    if provider and model:
        return f"{provider}:{model}"
    return ""


def newest_assistant_block(door, session):
    """Return the newest non-empty assistant block and total round count."""
    start = door.call("init", {"session": session})
    rounds = start.get("structure") or []
    for r in reversed(rounds):
        ranges = r.get("ranges") or []
        if not ranges:
            continue
        answer = door.call("blocks", {"session": session, "ranges": ranges})
        for block in reversed(answer.get("blocks") or []):
            if block.get("kind") == "assistant" and (block.get("content") or "").strip():
                return block, len(rounds)
    return None, len(rounds)


def last_block(door, session):
    """Return the very last block of the newest non-empty round."""
    try:
        start = door.call("init", {"session": session})
    except Refused:
        return None
    for r in reversed(start.get("structure") or []):
        ranges = r.get("ranges") or []
        if not ranges:
            continue
        try:
            answer = door.call("blocks", {"session": session, "ranges": ranges})
        except Refused:
            continue
        blocks = answer.get("blocks") or []
        if blocks:
            return blocks[-1]
    return None


def snapshot(door, session):
    """Capture a lightweight fingerprint of the newest assistant output before a turn."""
    try:
        block, rounds = newest_assistant_block(door, session)
    except Refused:
        return None, 0
    if not block:
        return None, rounds
    return (block.get("ts") or "", len(block.get("content") or ""), block.get("content") or ""), rounds


def ensure_hosted(door, session):
    """Attach session to bridge host list (idempotent)."""
    door.ask("host", "attach", {"session": session})


def hosted_map(door):
    """Return {session_id: is_turn_running} from host/list."""
    listing = door.ask("host", "list")
    return {
        int(item["session"]): bool(item.get("turn"))
        for item in (listing.get("sessions") or [])
        if item.get("session") is not None
    }


def wait_for_turn(door, session, interval=2.5, timeout=0.0, baseline=None, release=False):
    """Poll host/list until the current round completes, then return newest assistant text."""
    ensure_hosted(door, session)
    deadline = (time.monotonic() + timeout) if timeout and timeout > 0 else None
    saw_running = False
    idle_polls = 0
    base_sig, base_rounds = baseline if baseline is not None else (None, 0)

    try:
        while True:
            turns = hosted_map(door)
            if session not in turns:
                # Re-attach if bridge restarted or dropped; raise if session no longer exists.
                door.call("meta", {"session": session})
                ensure_hosted(door, session)
                turns = hosted_map(door)

            running = turns.get(session, False)
            if running:
                saw_running = True
                idle_polls = 0
            else:
                if saw_running:
                    break
                if baseline is not None:
                    cur_sig, cur_rounds = snapshot(door, session)
                    if cur_rounds > base_rounds or (cur_sig is not None and cur_sig != base_sig):
                        break
                idle_polls += 1
                # If no baseline was provided (standalone `wait`), return once we see idle twice.
                if baseline is None and idle_polls >= 2:
                    break

            if deadline is not None and time.monotonic() >= deadline:
                raise TimeoutError(
                    f"session {session} still running after {timeout}s (kept hosted; run `wait {session}` to continue)"
                )
            time.sleep(interval)

        block, _ = newest_assistant_block(door, session)
        return (block or {}).get("content") or ""
    finally:
        if release:
            try:
                door.ask("host", "release", {"session": session})
            except Refused:
                pass


def read_text_arg(args):
    if getattr(args, "text_file", None):
        return Path(args.text_file).read_text(encoding="utf-8")
    text = getattr(args, "text", None)
    if text == "-":
        return sys.stdin.read()
    if text is None and not sys.stdin.isatty():
        return sys.stdin.read()
    if not text:
        raise ValueError("empty message text")
    return text


def send_message(door, session, text, allow_mailbox=True):
    """Send a message to a session via submit, falling back to mailbox when busy."""
    payload = {"session": session, "text": text}
    block = last_block(door, session)
    if block and block.get("kind") == "assistant" and (block.get("content") or "").strip() and block.get("ts"):
        payload["prefix"] = f"[Replying to assistant message at {block['ts']}]"
    payload["suffix"] = f"[Sent at {time.strftime('%Y-%m-%d %H:%M:%S')}]"

    try:
        door.subscribe("submit", payload)
        return "submitted"
    except Refused as e:
        if e.code == "busy" and allow_mailbox:
            door.post("mailbox", payload)
            return "queued"
        raise


def cmd_list(door, args):
    rows = door.call("sessions").get("rows") or []
    hosted = hosted_map(door)
    if args.json:
        print(json.dumps({"sessions": rows, "hosted": hosted}, ensure_ascii=False, indent=2))
        return
    if not rows:
        print("(no sessions)")
        return
    for r in rows:
        sid = r.get("id")
        mark = "*" if sid in hosted else " "
        state = "running" if hosted.get(sid) else ("hosted" if sid in hosted else "idle")
        name = r.get("name") or "-"
        print(f"{mark} {sid}\t[{state}]\t{name}")


def cmd_new(door, args):
    payload = {"cwd": args.cwd or os.getcwd(), "fallback": False}
    if args.model and ":" in args.model:
        provider, model = args.model.split(":", 1)
        payload["model"] = {"provider": provider, "model": model}
    if args.effort:
        payload["effort"] = args.effort
    if args.profile:
        payload["profile"] = args.profile

    answer = door.post("init", payload)
    session = answer.get("session")
    if not session:
        raise RuntimeError("bridge did not return a session id")
    ensure_hosted(door, session)

    if args.text or args.text_file:
        text = read_text_arg(args)
        base = snapshot(door, session)
        status = send_message(door, session, text, allow_mailbox=True)
        if args.wait:
            reply = wait_for_turn(
                door,
                session,
                interval=args.interval,
                timeout=args.timeout,
                baseline=base,
                release=args.release,
            )
            print(f"[session {session}] ({status})")
            print(reply)
            return
    print(session)


def cmd_host(door, args):
    ensure_hosted(door, args.session)
    print(f"hosted {args.session}")


def cmd_release(door, args):
    door.ask("host", "release", {"session": args.session})
    print(f"released {args.session}")


def cmd_send(door, args):
    text = read_text_arg(args)
    ensure_hosted(door, args.session)
    base = snapshot(door, args.session)
    status = send_message(door, args.session, text, allow_mailbox=not args.no_mailbox)
    if not args.wait:
        print(f"{status} {args.session}")
        return

    deadline = (time.monotonic() + args.timeout) if args.timeout and args.timeout > 0 else None
    retries_left = 5
    try:
        while True:
            t0 = time.monotonic()
            remaining = max(1.0, deadline - t0) if deadline is not None else args.timeout
            reply = wait_for_turn(
                door,
                args.session,
                interval=args.interval,
                timeout=remaining,
                baseline=base,
                release=False,
            )
            elapsed = time.monotonic() - t0
            if (elapsed < 3.0 or "403" in reply) and retries_left > 0:
                retries_left -= 1
                reason = f"{elapsed:.2f}s (<3s)" if elapsed < 3.0 else "contains 403"
                print(
                    f"[retry] turn finished ({reason}), sending '1' ({retries_left} left)",
                    file=sys.stderr,
                )
                base = snapshot(door, args.session)
                send_message(door, args.session, "1", allow_mailbox=not args.no_mailbox)
                continue
            print(reply)
            return
    finally:
        if args.release:
            try:
                door.ask("host", "release", {"session": args.session})
            except Refused:
                pass


def cmd_wait(door, args):
    reply = wait_for_turn(
        door,
        args.session,
        interval=args.interval,
        timeout=args.timeout,
        baseline=None,
        release=args.release,
    )
    print(reply)


def cmd_read(door, args):
    block, _ = newest_assistant_block(door, args.session)
    if not block:
        print("", end="")
        return
    print(block.get("content") or "")


def cmd_usage(door, args):
    bill = door.call("usage", {"session": args.session})
    meta = door.call("meta", {"session": args.session})
    model_addr = address_of(meta)
    window = 0
    if model_addr:
        try:
            entry = door.call("config", {"key": f"models.model.{model_addr}"})
            window = int((entry.get("value") or {}).get("contextWindow") or 0)
        except Refused:
            window = 0

    context = int(bill.get("context") or 0)
    pct = (100.0 * context / window) if (context and window) else None

    if args.json:
        out = {
            "session": args.session,
            "model": model_addr,
            "context": context,
            "context_window": window,
            "context_percent": round(pct, 2) if pct is not None else None,
            "usage": bill,
        }
        print(json.dumps(out, ensure_ascii=False, indent=2))
        return

    print(f"session: {args.session}  model: {model_addr or '-'}")
    if window:
        mark = "~" if bill.get("estimated") else ""
        warn = "  [WARN >=20%]" if pct >= 20.0 else ""
        print(f"context: {mark}{context} / {window} ({pct:.1f}%){warn}")
    else:
        print(f"context: {context} (window unknown)")
    total = int(bill.get("total_tokens") or 0)
    print(
        f"tokens: total={total} prompt={int(bill.get('prompt_tokens') or 0)} "
        f"completion={int(bill.get('completion_tokens') or 0)}"
    )
    if bill.get("cny") is not None or bill.get("usd") is not None:
        print(f"cost: CNY {float(bill.get('cny') or 0):.4f} / USD {float(bill.get('usd') or 0):.4f}")


def cmd_compact(door, args):
    ensure_hosted(door, args.session)
    base = snapshot(door, args.session)
    payload = {"session": args.session}
    if args.focus:
        payload["focus"] = args.focus
    door.subscribe("compact", payload)
    if args.wait:
        # Compact runs a turn on the session; poll until host/list reports idle.
        deadline = (time.monotonic() + args.timeout) if args.timeout and args.timeout > 0 else None
        saw_running = False
        idle_polls = 0
        while True:
            running = hosted_map(door).get(args.session, False)
            if running:
                saw_running = True
                idle_polls = 0
            else:
                if saw_running:
                    break
                idle_polls += 1
                if idle_polls >= 3:
                    break
            if deadline is not None and time.monotonic() >= deadline:
                raise TimeoutError(f"timed out waiting for compact on session {args.session}")
            time.sleep(args.interval)
        print(f"compacted {args.session}")
    else:
        print(f"compacting {args.session}")


def cmd_interrupt(door, args):
    door.post("interrupt", {"session": args.session})
    print(f"interrupted {args.session}")


def build_parser():
    p = argparse.ArgumentParser(description="Supervisor CLI for MyPi bridge")
    p.add_argument("--host", default=DEFAULT_HOST)
    p.add_argument("--port", type=int, default=DEFAULT_PORT)
    p.add_argument("--adapter", default=DEFAULT_ADAPTER)

    sub = p.add_subparsers(dest="cmd", required=True)

    sp = sub.add_parser("list", help="List sessions")
    sp.add_argument("--json", action="store_true")
    sp.set_defaults(func=cmd_list)

    sp = sub.add_parser("new", help="Create a new session and host it")
    sp.add_argument("--cwd", default=None)
    sp.add_argument("--model", default=None, help="provider:model")
    sp.add_argument("--effort", default=None)
    sp.add_argument("--profile", default=None)
    sp.add_argument("--text", default=None)
    sp.add_argument("--text-file", default=None)
    sp.add_argument("--wait", action="store_true")
    sp.add_argument("--interval", type=float, default=2.5)
    sp.add_argument("--timeout", type=float, default=0.0)
    sp.add_argument("--release", action="store_true")
    sp.set_defaults(func=cmd_new)

    sp = sub.add_parser("host", help="Host a session on the bridge")
    sp.add_argument("session", type=int)
    sp.set_defaults(func=cmd_host)

    sp = sub.add_parser("release", help="Release a hosted session")
    sp.add_argument("session", type=int)
    sp.set_defaults(func=cmd_release)

    for name, default_wait in (("send", False), ("ask", True)):
        sp = sub.add_parser(
            name,
            help="Send a message and wait for the reply" if default_wait else "Send a message to a session",
        )
        sp.add_argument("session", type=int)
        sp.add_argument("text", nargs="?", default=None, help="Message text, or '-' for stdin")
        sp.add_argument("--text-file", default=None)
        sp.add_argument("--no-mailbox", action="store_true")
        sp.add_argument("--wait", action="store_true", default=default_wait)
        sp.add_argument("--interval", type=float, default=2.5)
        sp.add_argument("--timeout", type=float, default=0.0)
        sp.add_argument("--release", action="store_true")
        sp.set_defaults(func=cmd_send)

    sp = sub.add_parser("wait", help="Host and wait for current round to finish, then print reply")
    sp.add_argument("session", type=int)
    sp.add_argument("--interval", type=float, default=2.5)
    sp.add_argument("--timeout", type=float, default=0.0)
    sp.add_argument("--release", action="store_true")
    sp.set_defaults(func=cmd_wait)

    sp = sub.add_parser("read", help="Read newest assistant reply")
    sp.add_argument("session", type=int)
    sp.set_defaults(func=cmd_read)

    sp = sub.add_parser("usage", help="Show context usage and cost")
    sp.add_argument("session", type=int)
    sp.add_argument("--json", action="store_true")
    sp.set_defaults(func=cmd_usage)

    sp = sub.add_parser("compact", help="Compact session context")
    sp.add_argument("session", type=int)
    sp.add_argument("--focus", default=None)
    sp.add_argument("--wait", action="store_true")
    sp.add_argument("--interval", type=float, default=2.0)
    sp.add_argument("--timeout", type=float, default=0.0)
    sp.set_defaults(func=cmd_compact)

    sp = sub.add_parser("interrupt", help="Interrupt running turn")
    sp.add_argument("session", type=int)
    sp.set_defaults(func=cmd_interrupt)

    return p


def main():
    parser = build_parser()
    args = parser.parse_args()
    door = Door(args.host, args.port, args.adapter)
    try:
        args.func(door, args)
    except TimeoutError as e:
        print(f"timeout: {e}", file=sys.stderr)
        return 2
    except (Refused, ValueError, RuntimeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
