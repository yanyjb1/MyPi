#!/usr/bin/env python3
# Import DeepSeek web export sessions (directory or single JSON file) into MyPi SQLite storage.

import argparse
import json
import os
import pathlib
import sqlite3
import sys
from datetime import datetime
from typing import Any, Dict, List, Optional, Tuple


MEMO_TOOL_DEF: Dict[str, Any] = {
    "type": "function",
    "function": {
        "name": "memo",
        "description": (
            "Named notes shared with the user; they outlive compaction. "
            "Writes are current-scope only; reads take both scopes."
        ),
        "parameters": {
            "type": "object",
            "description": (
                "type is always needed. add and mod take name and content; del takes name. "
                "show and history take name. list takes scope only."
            ),
            "properties": {
                "intent": {
                    "type": "string",
                    "description": (
                        "Capitalized 2-6 word present participle; shown while the call runs. "
                        "Emit it first."
                    ),
                },
                "type": {
                    "type": "string",
                    "enum": ["add", "mod", "del", "show", "history", "list"],
                    "description": (
                        "`add` creates, `mod` appends a version, `del` removes every version, "
                        "`show` reads the latest version, `history` reads every version, "
                        "`list` lists names."
                    ),
                },
                "scope": {
                    "type": "string",
                    "enum": ["current", "global"],
                    "default": "current",
                    "description": "Where the memo lives. Writes are `current` only.",
                },
                "name": {"type": "string", "description": "Memo name."},
                "content": {"type": "string", "description": "The full memo body."},
            },
            "required": ["intent"],
        },
    },
}


def request_hash(model: str, provider: str, system: str, tools_json: str) -> str:
    h = 0xCBF29CE484222325
    mask = 0xFFFFFFFFFFFFFFFF
    for field in (model, provider, system, tools_json):
        data = field.encode("utf-8")
        for b in len(data).to_bytes(8, "big") + data:
            h ^= b
            h = (h * 0x100000001B3) & mask
    return f"{h:016x}"


def put_request_meta(
    cur: sqlite3.Cursor,
    model: str,
    provider: str,
    system: str,
    tools_json: str,
) -> int:
    digest = request_hash(model, provider, system, tools_json)
    row = cur.execute("SELECT request_id FROM request_meta WHERE hash = ?", (digest,)).fetchone()
    if row is not None:
        return int(row[0])
    cur.execute(
        "INSERT INTO request_meta (hash, model, provider, system, tools_json, baseline_prompt) "
        "VALUES (?, ?, ?, ?, ?, NULL)",
        (digest, model, provider, system, tools_json),
    )
    return int(cur.lastrowid)


def default_db_path() -> pathlib.Path:
    if env_data := os.environ.get("MYPI_DATA_DIR"):
        return pathlib.Path(env_data) / "history.db"
    if xdg := os.environ.get("XDG_DATA_HOME"):
        return pathlib.Path(xdg) / "mypi" / "history.db"
    return pathlib.Path.home() / ".local" / "share" / "mypi" / "history.db"


def fmt_ts(raw: Optional[str]) -> str:
    if not raw:
        return datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    try:
        dt = datetime.fromisoformat(raw.replace("Z", "+00:00"))
        return dt.astimezone().strftime("%Y-%m-%d %H:%M:%S")
    except ValueError:
        return raw[:19].replace("T", " ")


def compress_ranges(ids: List[int]) -> List[List[int]]:
    if not ids:
        return []
    out: List[List[int]] = []
    lo = hi = ids[0]
    for bid in ids[1:]:
        if bid == hi + 1:
            hi = bid
        else:
            out.append([lo, hi])
            lo = hi = bid
    out.append([lo, hi])
    return out


def extract_blocks(msg: Dict[str, Any], keep_risk: bool) -> List[Dict[str, Any]]:
    role = (msg.get("role") or "").upper()
    ts = fmt_ts(msg.get("inserted_at"))
    frags = msg.get("fragments") or []
    out: List[Dict[str, Any]] = []
    if role == "USER":
        parts = [
            f.get("content", "")
            for f in frags
            if (f.get("type") or "").upper() == "REQUEST" and f.get("content")
        ]
        text = "\n".join(parts)
        if not text and msg.get("content"):
            text = str(msg["content"])
        out.append({"type": "user", "content": text, "duration_ms": None, "ts": ts})
    elif role == "ASSISTANT":
        for f in frags:
            ftype = (f.get("type") or "").upper()
            content = f.get("content") or ""
            if ftype == "CONTENT_RISK" and not keep_risk:
                continue
            if ftype == "THINK":
                elapsed = f.get("elapsed_secs")
                dur = round(float(elapsed) * 1000) if elapsed is not None else None
                out.append({"type": "reasoning", "content": content, "duration_ms": dur, "ts": ts})
            elif ftype == "RESPONSE":
                out.append({"type": "assistant", "content": content, "duration_ms": None, "ts": ts})
            elif ftype == "CONTENT_RISK" and keep_risk:
                out.append({"type": "assistant", "content": content, "duration_ms": None, "ts": ts})
    return out


NodeKey = Tuple[int, int]


def build_paths(
    messages: List[Dict[str, Any]],
) -> Tuple[Dict[NodeKey, Dict[str, Any]], List[List[NodeKey]]]:
    raw_by_id: Dict[int, Dict[str, Any]] = {}
    raw_children: Dict[Optional[int], List[int]] = {}
    for m in messages:
        mid = int(m["id"])
        pid = int(m["parent_id"]) if m.get("parent_id") is not None else None
        raw_by_id[mid] = m
        raw_children.setdefault(pid, []).append(mid)

    # Split any USER node with multiple children into one USER node per child so each regenerated reply owns its own user block.
    by_key: Dict[NodeKey, Dict[str, Any]] = {}
    parent_of: Dict[NodeKey, Optional[NodeKey]] = {}
    for mid in sorted(raw_by_id.keys()):
        m = raw_by_id[mid]
        role = (m.get("role") or "").upper()
        kids = sorted(raw_children.get(mid, []))
        pid = int(m["parent_id"]) if m.get("parent_id") is not None else None
        base_parent: Optional[NodeKey] = (pid, 0) if pid is not None and pid in raw_by_id else None
        if role == "USER" and len(kids) > 1:
            for sub_idx, kid in enumerate(kids):
                key: NodeKey = (mid, sub_idx)
                by_key[key] = m
                parent_of[key] = base_parent
                parent_of[(kid, 0)] = key
        else:
            key = (mid, 0)
            by_key[key] = m
            if key not in parent_of:
                parent_of[key] = base_parent

    children: Dict[Optional[NodeKey], List[NodeKey]] = {}
    for key in sorted(by_key.keys()):
        children.setdefault(parent_of.get(key), []).append(key)

    roots = sorted(children.get(None, []))
    paths: List[List[NodeKey]] = []

    def dfs(node: NodeKey, trail: List[NodeKey]) -> None:
        kids = sorted(children.get(node, []))
        if not kids:
            paths.append(list(trail))
            return
        for k in kids:
            trail.append(k)
            dfs(k, trail)
            trail.pop()

    for r in roots:
        dfs(r, [r])
    return by_key, paths


def common_prefix_len(a: List[NodeKey], b: List[NodeKey]) -> int:
    n = min(len(a), len(b))
    i = 0
    while i < n and a[i] == b[i]:
        i += 1
    return i


def group_turns(
    path: List[NodeKey],
    by_key: Dict[NodeKey, Dict[str, Any]],
    msg_blocks: Dict[NodeKey, List[int]],
) -> List[Tuple[List[int], str]]:
    turns: List[Tuple[List[int], str]] = []
    i = 0
    while i < len(path):
        m = by_key[path[i]]
        role = (m.get("role") or "").upper()
        bids = list(msg_blocks.get(path[i], []))
        status = (m.get("status") or "FINISHED").upper()
        if role == "USER" and i + 1 < len(path):
            nxt = by_key[path[i + 1]]
            if (nxt.get("role") or "").upper() == "ASSISTANT":
                bids.extend(msg_blocks.get(path[i + 1], []))
                status = (nxt.get("status") or "FINISHED").upper()
                i += 2
            else:
                i += 1
        else:
            i += 1
        if not bids:
            continue
        stop = "interrupted" if status == "INCOMPLETE" else "stop"
        turns.append((bids, stop))
    return turns


def collect_session_files(target: pathlib.Path) -> List[pathlib.Path]:
    if target.is_file():
        return [target]
    sessions_dir = target / "chat_sessions"
    if not sessions_dir.is_dir():
        raise FileNotFoundError(f"chat_sessions directory not found under {target}")
    index_file = target / "chat_session_index.json"
    if index_file.is_file():
        index = json.loads(index_file.read_text(encoding="utf-8"))
        order = [entry["id"] for entry in index if isinstance(entry, dict) and "id" in entry]
        files = []
        seen = set()
        for sid in order:
            p = sessions_dir / f"{sid}.json"
            if p.is_file():
                files.append(p)
                seen.add(p.name)
        for p in sorted(sessions_dir.glob("*.json")):
            if p.name not in seen:
                files.append(p)
        return files
    return sorted(sessions_dir.glob("*.json"))


def import_session(
    conn: Optional[sqlite3.Connection],
    data: Dict[str, Any],
    provider: Optional[str],
    model: Optional[str],
    cwd: str,
    system: str,
    tools_json: str,
    keep_risk: bool,
    dry_run: bool,
) -> Dict[str, Any]:
    title = data.get("title") or data.get("id") or "DeepSeek Chat"
    started_at = fmt_ts(data.get("inserted_at"))
    messages = data.get("messages") or []
    by_key, paths = build_paths(messages)

    current_id = data.get("current_message_id")
    current_id = int(current_id) if current_id is not None else None
    root_idx = 0
    if current_id is not None:
        for i, path in enumerate(paths):
            if any(mid == current_id for mid, _ in path):
                root_idx = i
                break

    ordered_paths = [paths[root_idx]] + [p for i, p in enumerate(paths) if i != root_idx]
    distinct_roots = len({p[0] for p in ordered_paths if p})

    if dry_run:
        block_count = sum(len(extract_blocks(m, keep_risk)) for m in by_key.values())
        return {
            "title": title,
            "messages": len(messages),
            "nodes": len(by_key),
            "blocks": block_count,
            "branches": len(ordered_paths),
            "roots": distinct_roots,
        }

    assert conn is not None
    cur = conn.cursor()
    meta_id = put_request_meta(cur, model or "", provider or "", system, tools_json)
    msg_blocks: Dict[NodeKey, List[int]] = {}
    block_meta: Dict[int, Tuple[str, str, int, str]] = {}

    for key in sorted(by_key.keys()):
        specs = extract_blocks(by_key[key], keep_risk)
        ids: List[int] = []
        for spec in specs:
            cur.execute(
                "INSERT INTO blocks (type, content, duration_ms, ts) VALUES (?, ?, ?, ?)",
                (spec["type"], spec["content"], spec["duration_ms"], spec["ts"]),
            )
            bid = int(cur.lastrowid)
            ids.append(bid)
            block_meta[bid] = (
                spec["type"],
                spec["content"],
                len(spec["content"].encode("utf-8")),
                spec["ts"],
            )
        msg_blocks[key] = ids

    created: List[Tuple[int, List[NodeKey]]] = []
    root_session_id: Optional[int] = None

    for idx_branch, path in enumerate(ordered_paths):
        if idx_branch == 0:
            parent_session_id = None
        else:
            best_parent = root_session_id
            best_lcp = -1
            for existing_sid, existing_path in created:
                lcp = common_prefix_len(path, existing_path)
                if lcp > best_lcp:
                    best_lcp = lcp
                    best_parent = existing_sid
            parent_session_id = best_parent if best_lcp > 0 else root_session_id

        cur.execute(
            "INSERT INTO sessions (name, started_at, cwd, provider, model, anchor, meta, parent) "
            "VALUES (?, ?, ?, ?, ?, NULL, ?, ?)",
            (title, started_at, cwd, provider, model, meta_id, parent_session_id),
        )
        sid = int(cur.lastrowid)
        if idx_branch == 0:
            root_session_id = sid
        created.append((sid, path))

        turns = group_turns(path, by_key, msg_blocks)
        total_bytes = 0
        first_user: Optional[str] = None
        last_ts: Optional[str] = None

        for turn_idx, (bids, stop_reason) in enumerate(turns):
            ranges = compress_ranges(bids)
            cur.execute(
                "INSERT INTO turns (blocks, stop_reason, provider, model) VALUES (?, ?, ?, ?)",
                (json.dumps(ranges), stop_reason, provider, model),
            )
            tid = int(cur.lastrowid)
            cur.execute(
                "INSERT INTO session_turns (session_id, idx, turn_id, is_compaction) VALUES (?, ?, ?, 0)",
                (sid, turn_idx, tid),
            )
            for bid in bids:
                btype, bcontent, bbytes, bts = block_meta[bid]
                total_bytes += bbytes
                if first_user is None and btype == "user" and bcontent:
                    first_user = bcontent
                if bts and (last_ts is None or bts > last_ts):
                    last_ts = bts

        cur.execute(
            "INSERT INTO session_stats (session_id, first_user, bytes, last_ts, rounds, memos) "
            "VALUES (?, ?, ?, ?, ?, 0)",
            (sid, first_user, total_bytes, last_ts or started_at, len(turns)),
        )

    return {
        "title": title,
        "root_session": root_session_id,
        "messages": len(messages),
        "blocks": len(block_meta),
        "branches": len(created),
        "roots": distinct_roots,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Import DeepSeek web export into MyPi SQLite database.")
    parser.add_argument("source", help="Path to DeepSeek export directory or single session JSON file.")
    parser.add_argument("--db", type=pathlib.Path, default=None, help="Target MyPi SQLite database path.")
    parser.add_argument("--dry-run", action="store_true", help="Parse and print tree statistics without writing.")
    parser.add_argument("--keep-risk", action="store_true", help="Keep CONTENT_RISK fragments (filtered by default).")
    parser.add_argument("--provider", default=None, help="Optional provider name stored on imported sessions/turns (NULL = follow default model).")
    parser.add_argument("--model", default=None, help="Optional model name stored on imported sessions/turns (NULL = follow default model).")
    parser.add_argument("--cwd", default=None, help="Working directory stored on imported sessions (default: current directory).")
    parser.add_argument("--system", default="", help="Optional system prompt stored in request_meta (default: empty pure chat).")
    parser.add_argument("--system-file", type=pathlib.Path, default=None, help="Optional UTF-8 file containing the system prompt (overrides --system).")
    parser.add_argument("--with-memo", action="store_true", help="Include the built-in memo tool in request_meta (default: no tools).")
    args = parser.parse_args()

    cwd = str(pathlib.Path(args.cwd).expanduser().resolve()) if args.cwd else os.getcwd()
    system = args.system_file.expanduser().read_text(encoding="utf-8") if args.system_file else args.system
    tools_json = json.dumps([MEMO_TOOL_DEF], ensure_ascii=False) if args.with_memo else "[]"

    source = pathlib.Path(args.source).expanduser().resolve()
    files = collect_session_files(source)
    if not files:
        print("No session JSON files found.", file=sys.stderr)
        return 1

    conn: Optional[sqlite3.Connection] = None
    if not args.dry_run:
        db_path = args.db.expanduser().resolve() if args.db else default_db_path()
        if not db_path.exists():
            print(f"Database not found: {db_path}", file=sys.stderr)
            return 1
        conn = sqlite3.connect(str(db_path))
        conn.execute("PRAGMA foreign_keys = ON")

    try:
        if conn is not None:
            conn.execute("BEGIN")
        for path in files:
            data = json.loads(path.read_text(encoding="utf-8"))
            summary = import_session(
                conn,
                data,
                provider=args.provider,
                model=args.model,
                cwd=cwd,
                system=system,
                tools_json=tools_json,
                keep_risk=args.keep_risk,
                dry_run=args.dry_run,
            )
            mode = "DRY-RUN" if args.dry_run else "IMPORTED"
            print(f"[{mode}] {json.dumps(summary, ensure_ascii=False)}")
        if conn is not None:
            conn.commit()
    except Exception:
        if conn is not None:
            conn.rollback()
        raise
    finally:
        if conn is not None:
            conn.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
