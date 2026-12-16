#!/usr/bin/env python3
"""Fold per-platform bench_report.json files into bilingual Markdown comparison tables."""

import json
import os
import sys
from datetime import UTC, datetime
from pathlib import Path

# Stable column order regardless of artifact download order.
PLATFORM_ORDER = ["linux-x86_64", "linux-aarch64", "windows-x86_64", "macos-aarch64", "macos-x86_64"]
PLATFORM_LABEL = {
    "linux-x86_64": "Linux x86_64",
    "linux-aarch64": "Linux aarch64",
    "windows-x86_64": "Windows x86_64",
    "macos-aarch64": "macOS arm64",
    "macos-x86_64": "macOS x86_64",
}


def load_reports(root):
    return [json.loads(p.read_text(encoding="utf-8")) for p in sorted(root.glob("*/bench_report.json"))]


def num(value, unit, digits=2):
    return "—" if value is None else f"{value:.{digits}f} {unit}"


def pair(a, b, unit, digits=1):
    if a is None or b is None:
        return "—"
    return f"{a:.{digits}f} / {b:.{digits}f} {unit}"


def stage_range(stages, key, field):
    vals = [s[key][field] for s in stages if s[key].get("samples")]
    if not vals:
        return None
    return min(vals), max(vals)


def row_cold_server(r):
    return num(r.get("cold_start_with_server_ms"), "ms")


def row_cold_warm(r):
    return num(r.get("cold_start_warm_server_ms"), "ms")


def row_requests(r):
    req, wall = r.get("total_http_requests"), r.get("wall_secs")
    if req is None or wall is None:
        return "—"
    return f"{req} / {wall:.1f}s"


def row_server_rss(r):
    p = r.get("server_proc", {})
    return pair(p.get("rss_avg_mb"), p.get("rss_peak_mb"), "MB")


def row_tui_rss(r):
    p = r.get("tui_proc", {})
    return pair(p.get("rss_avg_mb"), p.get("rss_peak_mb"), "MB")


def row_resume(r):
    rr = stage_range(r.get("stages", []), "resume_first_frame", "p80_ms")
    return "—" if rr is None else f"{rr[0]:.2f} ~ {rr[1]:.2f} ms"


def row_scroll(r):
    p80 = stage_range(r.get("stages", []), "scroll_frames", "p80_ms")
    p99 = stage_range(r.get("stages", []), "scroll_frames", "p99_ms")
    if p80 is None or p99 is None:
        return "—"
    return f"{p80[0]:.2f} ~ {p80[1]:.2f} / {p99[0]:.2f} ~ {p99[1]:.2f} ms"


def row_idle(r):
    s, t = r.get("server_idle_cpu_pct"), r.get("tui_idle_cpu_pct")
    if s is None or t is None:
        return "—"
    return f"{s:.2f}% / {t:.2f}%"


ROWS = [
    ("cold_server", row_cold_server),
    ("cold_warm", row_cold_warm),
    ("requests", row_requests),
    ("server_rss", row_server_rss),
    ("tui_rss", row_tui_rss),
    ("resume", row_resume),
    ("scroll", row_scroll),
    ("idle", row_idle),
]

LABELS = {
    "zh": {
        "title": "# MyPi 三端性能汇总",
        "intro": "由 nightly 自动构建的二进制分别运行 `mypi {arg}` 实测生成，{meta}。",
        "stamp": "最后更新：{stamp}",
        "sha": "（{sha}）",
        "footer": "在本地运行 `mypi --bench --quick` 即可测得一份本机性能数据。",
        "cold_server": "冷启动（含拉起后台服务）",
        "cold_warm": "热启动（复用已运行后台）",
        "requests": "总 HTTP 请求 / 墙钟",
        "server_rss": "服务端 RSS（均值 / 峰值）",
        "tui_rss": "单 TUI 进程 RSS（均值 / 峰值）",
        "resume": "恢复历史会话首帧延迟（p80 范围）",
        "scroll": "历史区滚动帧耗时（p80 / p99 范围）",
        "idle": "空闲状态 CPU（服务端 / TUI）",
    },
    "en": {
        "title": "# MyPi Cross-Platform Benchmark",
        "intro": "Generated each nightly by running `mypi {arg}` on the freshly built binaries, {meta}.",
        "stamp": "last updated {stamp}",
        "sha": " ({sha})",
        "footer": "Running `mypi --bench --quick` locally yields a set of performance numbers for the machine it runs on.",
        "cold_server": "Cold start (including server boot)",
        "cold_warm": "Warm start (attaching to running server)",
        "requests": "Total HTTP requests / wall time",
        "server_rss": "Server RSS (avg / peak)",
        "tui_rss": "Per-process TUI RSS (avg / peak)",
        "resume": "Session resume first-frame latency (p80 range)",
        "scroll": "History scroll frame time (p80 / p99 range)",
        "idle": "Idle CPU (server / TUI)",
    },
}


def render(lang, columns, arg, stamp, sha):
    t = LABELS[lang]
    meta = t["stamp"].format(stamp=stamp) + (t["sha"].format(sha=sha) if sha else "")
    # Header row: first cell is the metric column title, then one cell per platform.
    metric_head = "指标" if lang == "zh" else "Metric"
    lines = [
        t["title"],
        "",
        t["intro"].format(arg=arg, meta=meta),
        "",
        "| " + metric_head + " | " + " | ".join(label for label, _ in columns) + " |",
        "| --- | " + " | ".join("---" for _ in columns) + " |",
    ]
    for key, fn in ROWS:
        lines.append(f"| {t[key]} | " + " | ".join(fn(r) for _, r in columns) + " |")
    lines += ["", t["footer"], ""]
    return "\n".join(lines)


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: combine_bench.py <reports_dir> <out_md>")
    root = Path(sys.argv[1])
    out = Path(sys.argv[2])

    reports = load_reports(root)
    if not reports:
        sys.exit(f"no bench_report.json found under {root}")
    reports.sort(
        key=lambda r: PLATFORM_ORDER.index(r["platform"]) if r.get("platform") in PLATFORM_ORDER else len(PLATFORM_ORDER)
    )
    columns = [(PLATFORM_LABEL.get(r.get("platform", "?"), r.get("platform", "?")), r) for r in reports]

    sha = os.environ.get("GITHUB_SHA", "")[:7]
    stamp = datetime.now(UTC).strftime("%Y-%m-%d")
    mode = "/".join(sorted({r.get("mode", "?") for r in reports}))
    arg = "--bench --quick" if mode == "quick" else "--bench"

    stem = out.with_suffix("")
    zh_path = Path(f"{stem}.md")
    en_path = Path(f"{stem}.en.md")
    zh_path.write_text(render("zh", columns, arg, stamp, sha), encoding="utf-8")
    en_path.write_text(render("en", columns, arg, stamp, sha), encoding="utf-8")
    print(f"wrote {zh_path} and {en_path}")


if __name__ == "__main__":
    main()
