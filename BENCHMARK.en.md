# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-01 (8fda3b2).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 28.31 ms | 30.59 ms | 29.72 ms | 29.39 ms | 29.82 ms | 192.07 ms | 158.66 ms | 180.75 ms | 189.44 ms |
| Warm start (attaching to running server) | 7.69 ms | 9.84 ms | 9.02 ms | 8.61 ms | 8.99 ms | 80.81 ms | 72.74 ms | 66.83 ms | 50.57 ms |
| Total wall time (requests) | 30.6s (3850 req) | 107.1s (3850 req) | 34.2s (3850 req) | 101.3s (3850 req) | 88.3s (3850 req) | 421.4s (3850 req) | 328.2s (3850 req) | 71.3s (3850 req) | 113.8s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 14.30 ms / 0.14% | 73.13 ms / 0.73% | 15.18 ms / 0.15% | 70.19 ms / 0.70% | 56.13 ms / 0.56% | 46.04 ms / 0.46% | 38.34 ms / 0.38% | 19.78 ms / 0.20% | 48.41 ms / 0.48% |
| TUI CPU cost (ms/req / steady-60fps core share) | 4.44 ms / 1.80% | 11.64 ms / 4.05% | 5.41 ms / 2.40% | 7.63 ms / 3.03% | 11.56 ms / 4.89% | 10.26 ms / 1.99% | 8.49 ms / 1.64% | 7.23 ms / 3.10% | 16.56 ms / 6.79% |
| Server burst CPU (avg / peak) | 188.1% / 278.5% | 266.3% / 383.1% | 177.9% / 272.9% | 270.3% / 384.2% | 248.6% / 355.9% | 42.1% / 174.3% | 45.1% / 160.1% | 109.4% / 195.3% | 167.8% / 281.9% |
| Per-process TUI burst CPU (avg / peak) | 21.7% / 55.0% | 13.3% / 54.9% | 23.1% / 50.0% | 8.6% / 35.0% | 17.0% / 49.9% | 3.3% / 46.8% | 3.6% / 45.6% | 13.2% / 32.3% | 20.3% / 84.2% |
| Server RSS (avg / peak) | 49.1 / 88.5 MB | 28.3 / 61.6 MB | 44.3 / 75.3 MB | 26.5 / 62.2 MB | 26.2 / 59.9 MB | 27.2 / 40.8 MB | 23.3 / 37.7 MB | 24.3 / 34.3 MB | 36.4 / 48.2 MB |
| Per-process TUI RSS (avg / peak) | 11.2 / 17.7 MB | 7.7 / 14.4 MB | 9.7 / 17.0 MB | 6.6 / 12.1 MB | 6.8 / 12.3 MB | 5.4 / 15.4 MB | 5.5 / 15.1 MB | 10.0 / 15.7 MB | 12.4 / 50.1 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 1.56% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 4.26 ~ 14.12 ms | 13.42 ~ 25.02 ms | 5.38 ~ 11.67 ms | 7.04 ~ 19.09 ms | 9.11 ~ 23.59 ms | 69.12 ~ 120.15 ms | 63.10 ~ 94.00 ms | 12.31 ~ 50.46 ms | 25.68 ~ 70.58 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.32 ms | 0.74 ms | 0.44 ms | 0.65 ms | 1.05 ms | 0.35 ms | 0.24 ms | 0.66 ms | 1.80 ms |
| Isolated scroll p99 (real terminal writes) | 1.66 ms | 4.20 ms | 2.81 ms | 3.65 ms | 4.07 ms | 1.98 ms | 1.71 ms | 2.20 ms | 7.31 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.26 / 5.13 / 10.09 ms | 2.42 / 8.94 / 26.55 ms | 1.18 / 4.79 / 11.88 ms | 1.30 / 5.31 / 11.22 ms | 2.80 / 9.06 / 20.00 ms | 0.46 / 23.86 / 207.67 ms | 0.40 / 20.98 / 221.77 ms | 0.79 / 20.70 / 253.37 ms | 3.12 / 154.12 / 271.37 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.37 / 0.93 / 3.60 | 0.36 / 0.88 | 1.50 / 1.83 / 1.92 | 6843 |
| 250 | 4 | 10.02 / 11.12 / 11.12 | 0 | 0.39 / 0.96 / 2.89 | 0.37 / 0.79 | 0.86 / 1.21 / 1.32 | 8034 |
| 500 | 3 | 14.12 / 14.12 / 14.12 | 0 | 0.46 / 1.13 / 2.83 | 0.44 / 0.99 | 0.54 / 0.96 / 1.24 | 6935 |
| 1000 | 2 | 5.33 / 5.33 / 5.33 | 0 | 0.36 / 1.27 / 2.17 | 0.35 / 1.17 | 1.91 / 2.17 / 2.51 | 8394 |
| 2000 | 1 | 4.26 / 4.26 / 4.26 | 0 | 0.32 / 1.66 / 1.98 | 0.32 / 1.66 | 0.52 / 1.27 / 1.34 | 5080 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.85 / 2.84 / 8.48 | 0.83 / 2.73 | 6.73 / 8.35 / 8.96 | 7226 |
| 250 | 4 | 19.29 / 21.24 / 21.24 | 0 | 0.88 / 2.69 / 7.06 | 0.84 / 2.68 | 3.50 / 3.73 / 3.78 | 8117 |
| 500 | 3 | 25.02 / 25.02 / 25.02 | 0 | 0.91 / 3.34 / 5.94 | 0.88 / 3.17 | 1.87 / 4.62 / 6.13 | 6365 |
| 1000 | 2 | 15.03 / 15.03 / 15.03 | 0 | 0.79 / 2.49 / 8.04 | 0.77 / 2.33 | 7.73 / 10.41 / 10.48 | 8166 |
| 2000 | 1 | 13.42 / 13.42 / 13.42 | 0 | 0.74 / 4.20 / 5.49 | 0.74 / 4.20 | 3.40 / 5.06 / 5.13 | 4709 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.44 / 1.17 / 2.69 | 0.43 / 1.05 | 2.21 / 2.52 / 2.60 | 7174 |
| 250 | 4 | 10.43 / 10.90 / 10.90 | 0 | 0.44 / 1.24 / 1.70 | 0.42 / 1.19 | 1.15 / 1.21 / 1.81 | 8358 |
| 500 | 3 | 11.67 / 11.67 / 11.67 | 0 | 0.53 / 1.47 / 1.98 | 0.48 / 1.29 | 1.25 / 1.73 / 2.64 | 6367 |
| 1000 | 2 | 6.13 / 6.13 / 6.13 | 0 | 0.41 / 1.26 / 2.71 | 0.41 / 1.19 | 2.26 / 2.81 / 2.83 | 8604 |
| 2000 | 1 | 5.38 / 5.38 / 5.38 | 0 | 0.44 / 2.81 / 3.10 | 0.43 / 2.81 | 1.06 / 2.07 / 2.50 | 6084 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.64 / 1.99 / 5.26 | 0.57 / 1.86 | 4.51 / 5.58 / 5.83 | 6466 |
| 250 | 4 | 14.85 / 17.04 / 17.04 | 0 | 0.65 / 1.91 / 6.93 | 0.57 / 1.70 | 2.64 / 4.21 / 4.40 | 8587 |
| 500 | 3 | 19.09 / 19.09 / 19.09 | 0 | 0.66 / 2.54 / 5.28 | 0.59 / 2.31 | 1.75 / 3.89 / 4.19 | 6514 |
| 1000 | 2 | 8.76 / 8.76 / 8.76 | 0 | 0.64 / 1.95 / 4.67 | 0.56 / 1.71 | 4.88 / 7.65 / 7.67 | 8910 |
| 2000 | 1 | 7.04 / 7.04 / 7.04 | 0 | 0.65 / 3.65 / 4.41 | 0.57 / 3.65 | 2.17 / 5.15 / 5.22 | 5807 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.04 / 2.21 / 5.71 | 1.02 / 2.10 | 3.43 / 6.21 / 6.46 | 6633 |
| 250 | 4 | 15.55 / 30.15 / 30.15 | 0 | 1.05 / 2.30 / 4.99 | 1.02 / 2.19 | 2.51 / 4.21 / 4.74 | 8570 |
| 500 | 3 | 23.59 / 23.59 / 23.59 | 0 | 1.09 / 2.48 / 5.21 | 1.07 / 2.42 | 2.26 / 3.44 / 3.84 | 6495 |
| 1000 | 2 | 12.47 / 12.47 / 12.47 | 0 | 0.95 / 2.49 / 5.24 | 0.91 / 2.36 | 4.78 / 7.11 / 7.17 | 8795 |
| 2000 | 1 | 9.11 / 9.11 / 9.11 | 0 | 1.05 / 4.07 / 5.05 | 1.03 / 4.07 | 3.99 / 4.98 / 5.07 | 5393 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.37 / 1.26 / 69.06 | 0.37 / 1.26 | 3.66 / 4.04 / 4.31 | 0 |
| 250 | 4 | 114.19 / 127.42 / 127.42 | 0 | 0.41 / 1.93 / 77.43 | 0.40 / 1.43 | 1.86 / 3.25 / 4.37 | 0 |
| 500 | 3 | 120.15 / 120.15 / 120.15 | 0 | 0.47 / 2.62 / 84.92 | 0.44 / 1.81 | 1.90 / 3.88 / 4.34 | 0 |
| 1000 | 2 | 110.69 / 110.69 / 110.69 | 0 | 0.39 / 1.71 / 65.04 | 0.39 / 1.61 | 1.21 / 2.41 / 2.71 | 0 |
| 2000 | 1 | 69.12 / 69.12 / 69.12 | 0 | 0.35 / 1.98 / 65.38 | 0.35 / 2.00 | 0.43 / 1.22 / 1.28 | 0 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.33 / 1.05 / 54.89 | 0.33 / 1.05 | 1.38 / 3.42 / 3.98 | 0 |
| 250 | 4 | 94.00 / 97.76 / 97.76 | 0 | 0.27 / 1.08 / 59.41 | 0.27 / 1.08 | 1.62 / 1.79 / 1.82 | 0 |
| 500 | 3 | 87.75 / 87.75 / 87.75 | 0 | 0.39 / 1.28 / 57.69 | 0.38 / 1.27 | 0.86 / 1.57 / 1.85 | 0 |
| 1000 | 2 | 78.78 / 78.78 / 78.78 | 0 | 0.34 / 1.31 / 57.19 | 0.34 / 1.28 | 0.87 / 1.63 / 2.16 | 0 |
| 2000 | 1 | 63.10 / 63.10 / 63.10 | 0 | 0.24 / 1.71 / 54.36 | 0.24 / 1.71 | 1.32 / 1.94 / 2.27 | 0 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.86 / 2.86 / 105.61 | 0.76 / 2.14 | 2.67 / 5.56 / 7.59 | 7159 |
| 250 | 4 | 35.81 / 37.80 / 37.80 | 0 | 0.87 / 1.86 / 10.12 | 0.79 / 1.62 | 1.29 / 2.82 / 2.91 | 7395 |
| 500 | 3 | 27.53 / 27.53 / 27.53 | 0 | 0.96 / 2.44 / 13.96 | 0.88 / 2.06 | 3.04 / 10.04 / 48.34 | 6010 |
| 1000 | 2 | 50.46 / 50.46 / 50.46 | 0 | 0.81 / 2.67 / 11.67 | 0.72 / 1.66 | 2.45 / 5.30 / 5.76 | 9167 |
| 2000 | 1 | 12.31 / 12.31 / 12.31 | 0 | 0.66 / 2.20 / 8.11 | 0.63 / 2.12 | 1.18 / 1.43 / 1.48 | 5173 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.07 / 11.34 / 67.47 | 1.44 / 5.14 | 4.00 / 6.48 / 13.83 | 6854 |
| 250 | 4 | 64.96 / 66.48 / 66.48 | 0 | 1.78 / 5.04 / 20.74 | 1.31 / 3.11 | 2.44 / 4.77 / 6.47 | 7624 |
| 500 | 3 | 70.58 / 70.58 / 70.58 | 0 | 1.52 / 2.95 / 16.08 | 1.15 / 2.22 | 2.24 / 3.59 / 4.38 | 5861 |
| 1000 | 2 | 41.48 / 41.48 / 41.48 | 0 | 2.22 / 6.86 / 21.84 | 1.47 / 2.91 | 5.46 / 6.61 / 6.81 | 8602 |
| 2000 | 1 | 25.68 / 25.68 / 25.68 | 0 | 1.80 / 7.31 / 19.04 | 1.43 / 5.42 | 3.31 / 4.84 / 6.44 | 5701 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.84 | 625.0 | 208.3 | 25.9 / 34.7 | 140.8 / 189.3 | 14.6 / 16.0 | 28.8 / 39.9 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 3.59 | 669.3 | 223.1 | 30.7 / 36.8 | 155.7 / 199.3 | 16.5 / 18.6 | 31.6 / 49.8 | 99 / 143 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 3.29 | 729.2 | 243.1 | 38.5 / 47.7 | 177.6 / 229.0 | 19.8 / 22.8 | 33.5 / 49.7 | 186 / 238 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 9.28 | 258.6 | 86.2 | 18.3 / 25.3 | 248.8 / 345.5 | 9.4 / 9.8 | 33.3 / 49.8 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.87 | 270.6 | 90.2 | 21.2 / 26.2 | 250.5 / 356.0 | 10.2 / 10.7 | 35.9 / 69.6 | 90 / 131 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.89 | 270.1 | 90.0 | 25.7 / 31.2 | 243.6 / 355.2 | 11.8 / 12.5 | 34.9 / 59.6 | 172 / 223 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.24 | 565.6 | 188.5 | 24.9 / 29.6 | 180.2 / 219.4 | 13.6 / 14.8 | 41.0 / 59.9 | 52 / 81 | 37 / 60 |
| 32 | 800 | 2400 | 800 | 0 | 4.02 | 597.3 | 199.1 | 29.0 / 37.1 | 203.0 / 239.2 | 15.6 / 17.7 | 44.9 / 69.8 | 98 / 139 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.36 | 551.0 | 183.7 | 36.1 / 43.3 | 201.1 / 239.0 | 19.0 / 22.4 | 41.9 / 59.8 | 179 / 241 | 133 / 204 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 9.16 | 262.0 | 87.3 | 17.9 / 24.5 | 215.7 / 288.6 | 8.5 / 9.0 | 26.5 / 39.9 | 52 / 81 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.86 | 270.7 | 90.2 | 21.4 / 25.7 | 227.4 / 277.9 | 9.4 / 10.1 | 26.7 / 39.8 | 97 / 126 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.83 | 271.7 | 90.6 | 25.7 / 32.2 | 220.0 / 288.2 | 11.1 / 12.0 | 27.7 / 59.5 | 179 / 225 | 133 / 204 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.72 | 310.8 | 103.6 | 17.2 / 24.9 | 231.1 / 308.1 | 7.6 / 7.9 | 30.3 / 49.8 | 52 / 79 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 7.57 | 317.2 | 105.7 | 19.7 / 25.3 | 240.7 / 347.0 | 8.3 / 8.8 | 31.5 / 69.7 | 96 / 122 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.17 | 293.9 | 98.0 | 23.5 / 27.5 | 224.3 / 353.7 | 9.6 / 10.3 | 29.6 / 59.6 | 181 / 233 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 20.61 | 116.5 | 38.8 | 18.8 / 22.3 | 107.1 / 326.3 | 10.1 / 11.5 | 12.0 / 108.8 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 16.63 | 144.4 | 48.1 | 23.6 / 28.8 | 139.1 / 326.1 | 12.7 / 14.1 | 15.2 / 93.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 16.92 | 141.8 | 47.3 | 33.8 / 42.5 | 140.6 / 373.1 | 16.9 / 18.4 | 18.5 / 93.5 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 21.63 | 111.0 | 37.0 | 19.8 / 23.9 | 80.1 / 285.8 | 10.8 / 12.1 | 14.7 / 109.2 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 16.17 | 148.4 | 49.5 | 26.6 / 32.9 | 112.5 / 315.4 | 14.5 / 16.1 | 18.1 / 109.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 16.61 | 144.5 | 48.2 | 40.4 / 49.1 | 122.9 / 301.7 | 21.6 / 23.3 | 18.7 / 109.0 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.82 | 306.9 | 102.3 | 17.7 / 21.2 | 135.6 / 195.8 | 8.8 / 9.5 | 22.1 / 29.1 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 5.91 | 406.0 | 135.3 | 21.1 / 25.3 | 173.1 / 247.0 | 10.0 / 10.8 | 27.7 / 38.4 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 5.73 | 419.0 | 139.7 | 27.6 / 33.6 | 185.3 / 257.8 | 12.8 / 13.9 | 29.6 / 41.9 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 13.74 | 174.6 | 58.2 | 14.8 / 17.0 | 181.1 / 275.9 | 8.0 / 8.9 | 32.9 / 54.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 11.24 | 213.5 | 71.2 | 18.4 / 21.8 | 199.0 / 316.7 | 8.8 / 9.7 | 37.8 / 66.0 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 12.04 | 199.3 | 66.4 | 23.6 / 27.9 | 191.5 / 343.7 | 10.9 / 11.9 | 35.7 / 80.1 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
