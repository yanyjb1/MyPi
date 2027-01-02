#!/usr/bin/env python3
"""Fold per-platform bench_report.json files into bilingual Markdown comparison reports."""

import json
import os
import sys
from datetime import UTC, datetime
from pathlib import Path

# Stable column order regardless of artifact download order.
PLATFORM_ORDER = [
    "linux-x86_64",
    "linux-x86_64-musl",
    "linux-aarch64",
    "linux-aarch64-musl",
    "linux-x86-musl",
    "linux-x86",
    "windows-x86_64",
    "windows-x86",
    "macos-aarch64",
    "macos-x86_64",
]
PLATFORM_LABEL = {
    "linux-x86_64": "Linux x86_64",
    "linux-x86_64-musl": "Linux x86_64 musl",
    "linux-aarch64": "Linux aarch64",
    "linux-aarch64-musl": "Linux aarch64 musl",
    "linux-x86-musl": "Linux i686 musl",
    "linux-x86": "Linux i686",
    "windows-x86_64": "Windows x86_64",
    "windows-x86": "Windows i686",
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


def stage_vals(stages, key, field):
    return [s[key][field] for s in stages if s.get(key, {}).get("samples")]


def row_host(r):
    h = r.get("host") or {}
    cores, mem = h.get("cpu_cores"), h.get("mem_gb")
    if not cores and not mem:
        return "—"
    parts = []
    if cores:
        parts.append(f"{cores}C")
    if mem:
        parts.append(f"{mem:.1f} GB")
    return " / ".join(parts)


def row_cold_server(r):
    return num(r.get("cold_start_with_server_ms"), "ms")


def row_cold_warm(r):
    return num(r.get("cold_start_warm_server_ms"), "ms")


def row_wall(r):
    req, wall, turns_wall = r.get("total_http_requests"), r.get("wall_secs"), r.get("turns_wall_secs")
    if not req or not turns_wall:
        return "—"
    return f"{turns_wall:.1f}s @ {req / turns_wall:.0f} req/s (total {wall:.1f}s)"


def row_server_cpu_cost(r):
    stages = r.get("stages") or []
    pct = r.get("server_daily_cpu_pct")
    if not stages or pct is None:
        return "—"
    vals = [s["server_cpu_ms_per_req"] for s in stages]
    return f"{min(vals):.2f} ~ {max(vals):.2f} ms / {pct:.2f}%"


def row_tui_cpu_cost(r):
    ms, pct = r.get("tui_cpu_ms_per_req"), r.get("tui_scroll_60fps_cpu_pct")
    if ms is None or pct is None:
        return "—"
    return f"{ms:.2f} ms / {pct:.2f}%"


def row_server_burst_cpu(r):
    stages = r.get("stages") or []
    peak = (r.get("server_proc") or {}).get("cpu_peak_pct")
    if not stages or peak is None:
        return "—"
    avgs = [s["server_cpu_avg_pct"] for s in stages]
    return f"{min(avgs):.1f}% ~ {max(avgs):.1f}% / {peak:.1f}%"


def row_tui_burst_cpu(r):
    p = r.get("tui_proc", {})
    a, b = p.get("cpu_avg_pct"), p.get("cpu_peak_pct")
    if a is None or b is None:
        return "—"
    return f"{a:.1f}% / {b:.1f}%"


def row_server_rss(r):
    stages = r.get("stages") or []
    peak = (r.get("server_proc") or {}).get("rss_peak_mb")
    if not stages or peak is None:
        return "—"
    avgs = [s["server_rss_avg_mb"] for s in stages]
    return f"{min(avgs):.1f} ~ {max(avgs):.1f} / {peak:.1f} MB"


def row_tui_rss(r):
    p = r.get("tui_proc", {})
    return pair(p.get("rss_avg_mb"), p.get("rss_peak_mb"), "MB")


def row_server_thr_fd(r):
    return fmt_opt_pair(r.get("server_threads_peak"), r.get("server_fd_peak"))


def row_idle(r):
    s, t = r.get("server_idle_cpu_pct"), r.get("tui_idle_cpu_pct")
    if s is None or t is None:
        return "—"
    return f"{s * 10:.2f}‰ / {t * 10:.2f}‰"


def row_resume_p80(r):
    vals = stage_vals(r.get("stages", []), "resume_first_frame", "p80_ms")
    if not vals:
        return "—"
    return f"{min(vals):.2f} ~ {max(vals):.2f} ms"


def row_resume_over200(r):
    stages = r.get("stages", [])
    total = sum(s.get("resume_first_frame", {}).get("samples", 0) for s in stages)
    over = sum(s.get("resume_first_frame", {}).get("over_200ms", 0) for s in stages)
    if total == 0:
        return "—"
    return f"{over} / {total}"


def row_scroll_field(r, field):
    # Isolated per-session pure-scroll wall time; every stage is measured alone, so the last milestone is the single-session figure.
    stages = r.get("stages", [])
    last = next((s["scroll_frames"][field] for s in reversed(stages) if s.get("scroll_frames", {}).get("samples")), None)
    return "—" if last is None else f"{last:.2f} ms"


def row_concurrent(r):
    c = r.get("concurrent_scroll") or {}
    if not c.get("samples"):
        return "—"
    return f"{c['p80_ms']:.2f} / {c['p99_ms']:.2f} / {c['max_ms']:.2f} ms"


def row_live_typing(r):
    t = r.get("live_typing") or {}
    if not t.get("samples"):
        return "—"
    return f"{t['p80_ms']:.2f} / {t['p99_ms']:.2f} / {t['max_ms']:.2f} ms ({t['samples']})"


def row_typing_burst(r):
    t = r.get("typing_burst") or {}
    if not t.get("samples"):
        return "—"
    return f"{t['p80_ms']:.2f} / {t['p99_ms']:.2f} / {t['max_ms']:.2f} ms ({t['samples']})"


def row_resize(r):
    rz = r.get("resize") or {}
    if not rz.get("samples"):
        return "—"
    bpf = r.get("resize_bytes_per_frame") or 0
    return f"{rz['p80_ms']:.2f} / {rz['p99_ms']:.2f} / {rz['max_ms']:.2f} ms ({bpf} B/f)"


def row_scroll_p80(r):
    return row_scroll_field(r, "p80_ms")


def row_scroll_p99(r):
    return row_scroll_field(r, "p99_ms")


ROWS = [
    ("host", row_host),
    ("cold_server", row_cold_server),
    ("cold_warm", row_cold_warm),
    ("wall", row_wall),
    ("server_cpu_cost", row_server_cpu_cost),
    ("tui_cpu_cost", row_tui_cpu_cost),
    ("server_burst_cpu", row_server_burst_cpu),
    ("tui_burst_cpu", row_tui_burst_cpu),
    ("server_rss", row_server_rss),
    ("server_thr_fd", row_server_thr_fd),
    ("tui_rss", row_tui_rss),
    ("idle", row_idle),
    ("resume_p80", row_resume_p80),
    ("resume_over200", row_resume_over200),
    ("scroll_p80", row_scroll_p80),
    ("scroll_p99", row_scroll_p99),
    ("concurrent", row_concurrent),
    ("live_typing", row_live_typing),
    ("typing_burst", row_typing_burst),
    ("resize", row_resize),
]

LABELS = {
    "zh": {
        "title": "# MyPi 跨平台性能基准",
        "intro": "由 nightly 自动构建的各平台二进制运行 `mypi {arg}` 实测生成，{meta}。",
        "stamp": "最后更新：{stamp}",
        "sha": "（{sha}）",
        "workload": (
            "压测工况：5 个独立 TUI 进程并发连接同一后台服务，跨越 5 个里程碑（500 / 750 / 1000 / 1500 / 2000 轮）累计完成 5750 次 HTTP 请求；"
            "帧耗时在五路回合全部结束后逐会话单独挂载测量，机器空闲，单会话、真写终端。"
        ),
        "notes": (
            "说明：交叉编译产物（Android Termux、OpenHarmony、FreeBSD x86_64、Windows ARM64、Linux ARMv7 / RISC-V 64 / LoongArch64）因未在原生 CI 环境运行未计入；"
            "Windows 总耗时包含约 900 次 `shell` 工具调用拉起 `pwsh.exe` 的进程开销，"
            "评估 MyPi 自身效率请重点参考单请求 CPU 成本与内存占用。"
            "内存口径在各平台略有差异（Linux 为 RSS，Windows 为 PrivateUsage，macOS 为 phys_footprint），更适合同平台纵向对比。"
        ),
        "metric_head": "指标",
        "host": "测试机规格（核心 / 内存）",
        "cold_server": "冷启动（含拉起后台服务）",
        "cold_warm": "热启动（复用已运行后台）",
        "wall": "回合压测耗时 / 吞吐（整套总耗时）",
        "server_cpu_cost": "服务端单请求 CPU（1~5 并发区间 / 日常 @10s）",
        "tui_cpu_cost": "TUI 单请求 CPU（ms/req / 稳态 60fps 单核占比）",
        "server_burst_cpu": "服务端压测突发 CPU（1~5 并发均值区间 / 峰值）",
        "tui_burst_cpu": "单 TUI 压测突发 CPU（均值 / 峰值）",
        "server_rss": "服务端 RSS（1~5 并发均值区间 / 峰值）",
        "server_thr_fd": "服务端线程 / FD 峰值",
        "tui_rss": "单 TUI 进程 RSS（均值 / 峰值）",
        "idle": "空闲状态 CPU（服务端 / TUI，‰）",
        "resume_p80": "恢复历史首帧延迟 p80（500~2000 轮）",
        "resume_over200": "恢复首帧超 200ms 次数",
        "scroll_p80": "隔离单会话滚动帧 p80（真写终端）",
        "scroll_p99": "隔离单会话滚动帧 p99（真写终端）",
        "concurrent": "并发滚动压力 p80 / p99 / max（调度争核，非单帧延迟）",
        "live_typing": "流式输出中编辑按键 p80 / p99 / max（单焦点 CJK/撤销/补全）",
        "typing_burst": "2000 轮后 3 秒狂想连击 p80 / p99 / max（零间隔按键）",
        "resize": "2000 轮后动态窗口 resize p80 / p99 / max（60x24~160x50）",
        "stage_title": "## 各平台分阶段明细",
        "stage_summary": "{label} 分阶段明细（{host}）",
        "stage_summary_no_host": "{label} 分阶段明细",
        "srv_stage_title": "服务端分阶段明细（纯回合压测窗口，不含滚动空闲期）",
        "srv_stage_headers": [
            "里程碑",
            "活跃并发",
            "请求数",
            "阶段耗时 (s)",
            "req/s",
            "单请求 CPU (ms)",
            "Srv CPU 均值/峰值 %",
            "Srv RSS 均值/峰值 MB",
            "Srv thr/fd",
        ],
        "tui_stage_title": "TUI 分阶段明细（隔离单会话测量）",
        "tui_stage_headers": [
            "里程碑",
            "活跃会话",
            "恢复首帧 p80 / p99 / max (ms)",
            ">200ms",
            "隔离滚动墙钟 p80 / p99 / max (ms)",
            "滚动 CPU p80 / p99 (ms)",
            "重铺 p80 / p99 / max (ms)",
            "字节/帧",
        ],
        "orch_title": "## 编排器压测明细（隔离进程）",
        "orch_summary": "{label} 编排器三档明细（{host}）",
        "orch_summary_no_host": "{label} 编排器三档明细",
        "orch_headers": [
            "并发",
            "角色",
            "回合回复",
            "探针",
            "失败",
            "总耗时 (s)",
            "turn/s",
            "probe/s",
            "Srv RSS 均值/峰值 MB",
            "Srv CPU 均值/峰值 %",
            "Orch RSS 均值/峰值 MB",
            "Orch CPU 均值/峰值 %",
            "Srv thr/fd",
            "Orch thr/fd",
        ],
        "footer": "在本地运行 `mypi --bench` 可测得 TUI 与编排器基线数据；也可用 `--bench tui` 或 `--bench orch` 单独运行，并配合 `--rate <n>` 调整负载倍率。",
    },
    "en": {
        "title": "# MyPi Cross-Platform Benchmark",
        "intro": "Generated each nightly by running `mypi {arg}` on the freshly built binaries, {meta}.",
        "stamp": "last updated {stamp}",
        "sha": " ({sha})",
        "workload": (
            "Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (500 / 750 / 1000 / 1500 / 2000 turns), "
            "totaling 5,750 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes."
        ),
        "notes": (
            "Notes: Cross-compiled targets (Android Termux, OpenHarmony, FreeBSD x86_64, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. "
            "Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe`; "
            "use per-request CPU cost and memory to compare MyPi's own overhead. "
            "Memory figures use native OS counters (RSS on Linux, PrivateUsage on Windows, phys_footprint on macOS) and are best compared within the same platform."
        ),
        "metric_head": "Metric",
        "host": "Runner spec (cores / RAM)",
        "cold_server": "Cold start (including server boot)",
        "cold_warm": "Warm start (attaching to running server)",
        "wall": "Turns wall / throughput (total bench wall)",
        "server_cpu_cost": "Server CPU cost (1~5 sess range / est. @10s)",
        "tui_cpu_cost": "TUI CPU cost (ms/req / steady-60fps core share)",
        "server_burst_cpu": "Server burst CPU (1~5 sess avg range / peak)",
        "tui_burst_cpu": "Per-process TUI burst CPU (avg / peak)",
        "server_rss": "Server RSS (1~5 sess avg range / peak)",
        "server_thr_fd": "Server threads / FD peak",
        "tui_rss": "Per-process TUI RSS (avg / peak)",
        "idle": "Idle CPU (server / TUI, ‰)",
        "resume_p80": "Session resume first-frame p80 (500~2000 turns)",
        "resume_over200": "Session resume frames >200ms",
        "scroll_p80": "Isolated scroll p80 (real terminal writes)",
        "scroll_p99": "Isolated scroll p99 (real terminal writes)",
        "concurrent": "Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency)",
        "live_typing": "Live typing under stream p80 / p99 / max (1 focused session, CJK/undo/completion)",
        "typing_burst": "3s zero-gap typing burst after 2000 turns p80 / p99 / max",
        "resize": "Dynamic terminal resize after 2000 turns p80 / p99 / max (60x24~160x50)",
        "stage_title": "## Per-Stage Breakdown",
        "stage_summary": "{label} per-stage breakdown ({host})",
        "stage_summary_no_host": "{label} per-stage breakdown",
        "srv_stage_title": "Server per-stage breakdown (turn window only, excluding idle scroll)",
        "srv_stage_headers": [
            "Milestone",
            "Sessions",
            "Reqs",
            "Wall s",
            "req/s",
            "CPU ms/req",
            "Srv CPU avg/peak %",
            "Srv RSS avg/peak MB",
            "Srv thr/fd",
        ],
        "tui_stage_title": "TUI per-stage breakdown (isolated single-session pass)",
        "tui_stage_headers": [
            "Milestone",
            "Sessions",
            "Resume 1st p80 / p99 / max (ms)",
            ">200ms",
            "Isolated scroll wall p80 / p99 / max (ms)",
            "Scroll CPU p80 / p99 (ms)",
            "Reflow p80 / p99 / max (ms)",
            "Bytes/frame",
        ],
        "orch_title": "## Orchestra Benchmark (Isolated Subprocesses)",
        "orch_summary": "{label} orchestra tiers ({host})",
        "orch_summary_no_host": "{label} orchestra tiers",
        "orch_headers": [
            "Tier",
            "Roles",
            "Turns",
            "Probes",
            "Fails",
            "Wall s",
            "turn/s",
            "probe/s",
            "Srv RSS avg/peak MB",
            "Srv CPU avg/peak %",
            "Orch RSS avg/peak MB",
            "Orch CPU avg/peak %",
            "Srv thr/fd",
            "Orch thr/fd",
        ],
        "footer": "Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.",
    },
}


def render_stage_block(lang, label, r):
    t = LABELS[lang]
    stages = r.get("stages") or []
    if not stages:
        return []
    host = row_host(r)
    if host != "—":
        summary = t["stage_summary"].format(label=label, host=host)
    else:
        summary = t["stage_summary_no_host"].format(label=label)
    srv_headers = t["srv_stage_headers"]
    tui_headers = t["tui_stage_headers"]
    lines = [
        "<details>",
        f"<summary>{summary}</summary>",
        "",
        t["srv_stage_title"],
        "",
        "| " + " | ".join(srv_headers) + " |",
        "| " + " | ".join("---:" for _ in srv_headers) + " |",
    ]
    for st in stages:
        lines.append(
            f"| {st['milestone']} | {st['sessions_active']} | "
            f"{st['requests']} | {st['wall_secs']:.2f} | {st['req_per_sec']:.1f} | "
            f"{st['server_cpu_ms_per_req']:.2f} | "
            f"{st['server_cpu_avg_pct']:.1f} / {st['server_cpu_peak_pct']:.1f} | "
            f"{st['server_rss_avg_mb']:.1f} / {st['server_rss_peak_mb']:.1f} | "
            f"{fmt_opt_pair(st.get('server_threads_peak'), st.get('server_fd_peak'))} |"
        )
    lines += [
        "",
        t["tui_stage_title"],
        "",
        "| " + " | ".join(tui_headers) + " |",
        "| " + " | ".join("---:" for _ in tui_headers) + " |",
    ]
    for st in stages:
        rf = st.get("resume_first_frame", {})
        sc = st.get("scroll_frames", {})
        cpu = st.get("scroll_cpu", {})
        rl = st.get("reflow", {})
        rf_cell = f"{rf['p80_ms']:.2f} / {rf['p99_ms']:.2f} / {rf['max_ms']:.2f}" if rf.get("samples") else "—"
        sc_cell = f"{sc['p80_ms']:.2f} / {sc['p99_ms']:.2f} / {sc['max_ms']:.2f}" if sc.get("samples") else "—"
        cpu_cell = f"{cpu['p80_ms']:.2f} / {cpu['p99_ms']:.2f}" if cpu.get("samples") else "—"
        rl_cell = f"{rl['p80_ms']:.2f} / {rl['p99_ms']:.2f} / {rl['max_ms']:.2f}" if rl.get("samples") else "—"
        samples = sc.get("samples", 0)
        bpf = st.get("scroll_bytes", 0) // samples if samples else 0
        lines.append(
            f"| {st.get('milestone', '—')} | {st.get('sessions_active', '—')} | "
            f"{rf_cell} | {rf.get('over_200ms', 0)} | {sc_cell} | {cpu_cell} | {rl_cell} | {bpf} |"
        )
    lines += ["", "</details>", ""]
    return lines


def fmt_opt_pair(a, b):
    if a is None and b is None:
        return "—"
    left = "—" if a is None else str(a)
    right = "—" if b is None else str(b)
    return f"{left} / {right}"


def render_orch_block(lang, label, r):
    t = LABELS[lang]
    tiers = (r.get("orchestra") or {}).get("tiers") or []
    if not tiers:
        return []
    host = row_host(r)
    if host != "—":
        summary = t["orch_summary"].format(label=label, host=host)
    else:
        summary = t["orch_summary_no_host"].format(label=label)
    headers = t["orch_headers"]
    lines = [
        "<details>",
        f"<summary>{summary}</summary>",
        "",
        "| " + " | ".join(headers) + " |",
        "| " + " | ".join("---:" for _ in headers) + " |",
    ]
    for tier in tiers:
        sp = tier.get("server_proc") or {}
        op = tier.get("orch_proc") or {}
        lines.append(
            f"| {tier.get('concurrency', '—')} | {tier.get('roles', '—')} | "
            f"{tier.get('turns', 0)} | {tier.get('probes', 0)} | {tier.get('fails', 0)} | "
            f"{tier.get('wall_secs', 0.0):.2f} | {tier.get('turns_per_sec', 0.0):.1f} | {tier.get('probes_per_sec', 0.0):.1f} | "
            f"{sp.get('rss_avg_mb', 0.0):.1f} / {sp.get('rss_peak_mb', 0.0):.1f} | "
            f"{sp.get('cpu_avg_pct', 0.0):.1f} / {sp.get('cpu_peak_pct', 0.0):.1f} | "
            f"{op.get('rss_avg_mb', 0.0):.1f} / {op.get('rss_peak_mb', 0.0):.1f} | "
            f"{op.get('cpu_avg_pct', 0.0):.1f} / {op.get('cpu_peak_pct', 0.0):.1f} | "
            f"{fmt_opt_pair(tier.get('server_threads_peak'), tier.get('server_fd_peak'))} | "
            f"{fmt_opt_pair(tier.get('orch_threads_peak'), tier.get('orch_fd_peak'))} |"
        )
    lines += ["", "</details>", ""]
    return lines


def render(lang, columns, arg, stamp, sha):
    t = LABELS[lang]
    meta = t["stamp"].format(stamp=stamp) + (t["sha"].format(sha=sha) if sha else "")
    lines = [
        t["title"],
        "",
        t["intro"].format(arg=arg, meta=meta),
        "",
        t["workload"],
        "",
        t["notes"],
        "",
        "| " + t["metric_head"] + " | " + " | ".join(label for label, _ in columns) + " |",
        "| --- | " + " | ".join("---:" for _ in columns) + " |",
    ]
    for key, fn in ROWS:
        lines.append(f"| {t[key]} | " + " | ".join(fn(r) for _, r in columns) + " |")
    lines += ["", t["stage_title"], ""]
    for label, r in columns:
        lines.extend(render_stage_block(lang, label, r))
    if any((r.get("orchestra") or {}).get("tiers") for _, r in columns):
        lines += [t["orch_title"], ""]
        for label, r in columns:
            lines.extend(render_orch_block(lang, label, r))
    lines += [t["footer"], ""]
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
    arg = "--bench orch" if mode == "orch" else ("--bench tui" if mode == "tui" and not any(r.get("orchestra") for r in reports) else "--bench")

    out.parent.mkdir(parents=True, exist_ok=True)
    stem = out.with_suffix("")
    zh_path = Path(f"{stem}.md")
    en_path = Path(f"{stem}.en.md")
    zh_path.write_text(render("zh", columns, arg, stamp, sha), encoding="utf-8")
    en_path.write_text(render("en", columns, arg, stamp, sha), encoding="utf-8")
    print(f"wrote {zh_path} and {en_path}")


if __name__ == "__main__":
    main()
