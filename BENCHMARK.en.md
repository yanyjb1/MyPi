# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-24 (311017c).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.10 ms | 110.91 ms | 42.08 ms | 76.26 ms | 30.67 ms | 854.14 ms | 498.16 ms | 153.01 ms | 124.84 ms |
| Warm start (attaching to running server) | 8.46 ms | 8.45 ms | 10.25 ms | 8.83 ms | 8.18 ms | 89.01 ms | 75.51 ms | 25.37 ms | 31.36 ms |
| Total wall time (requests) | 25.2s (3850 req) | 38.1s (3850 req) | 33.2s (3850 req) | 40.5s (3850 req) | 35.8s (3850 req) | 310.6s (3850 req) | 267.4s (3850 req) | 49.4s (3850 req) | 130.6s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 9.74 ms / 0.10% | 15.01 ms / 0.15% | 12.74 ms / 0.13% | 16.53 ms / 0.17% | 14.25 ms / 0.14% | 21.47 ms / 0.21% | 20.17 ms / 0.20% | 12.02 ms / 0.12% | 38.79 ms / 0.39% |
| TUI CPU cost (ms/req / steady-60fps core share) | 5.31 ms / 2.71% | 8.00 ms / 4.32% | 6.17 ms / 3.01% | 7.84 ms / 3.89% | 7.42 ms / 4.28% | 9.77 ms / 3.34% | 9.21 ms / 3.29% | 6.35 ms / 3.01% | 20.69 ms / 10.52% |
| Server burst CPU (avg / peak) | 157.2% / 229.0% | 157.6% / 234.7% | 154.0% / 209.8% | 162.8% / 249.7% | 159.1% / 234.7% | 26.6% / 207.8% | 29.1% / 218.3% | 96.9% / 157.8% | 115.7% / 244.8% |
| Per-process TUI burst CPU (avg / peak) | 29.3% / 60.0% | 25.0% / 50.0% | 25.5% / 50.0% | 23.4% / 50.0% | 26.4% / 55.0% | 3.5% / 54.8% | 3.7% / 39.0% | 18.2% / 38.8% | 20.3% / 67.1% |
| Server RSS (avg / peak) | 44.5 / 78.8 MB | 27.3 / 59.3 MB | 38.5 / 74.0 MB | 26.0 / 56.8 MB | 25.7 / 57.0 MB | 29.8 / 47.7 MB | 29.1 / 45.9 MB | 23.6 / 26.0 MB | 30.6 / 43.1 MB |
| Per-process TUI RSS (avg / peak) | 10.6 / 19.8 MB | 7.4 / 12.2 MB | 9.2 / 18.8 MB | 6.4 / 14.3 MB | 6.4 / 11.4 MB | 13.1 / 18.0 MB | 13.3 / 17.7 MB | 7.9 / 13.1 MB | 8.4 / 36.7 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 5.77 ~ 15.43 ms | 7.74 ~ 17.08 ms | 7.42 ~ 15.39 ms | 7.14 ~ 20.89 ms | 8.01 ~ 18.45 ms | 62.10 ~ 98.74 ms | 54.48 ~ 147.90 ms | 12.50 ~ 41.03 ms | 47.21 ~ 222.07 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 2 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.45 ms | 0.68 ms | 0.48 ms | 0.75 ms | 0.71 ms | 0.57 ms | 0.49 ms | 0.96 ms | 2.40 ms |
| Isolated scroll p99 (real terminal writes) | 1.40 ms | 2.34 ms | 2.15 ms | 2.80 ms | 1.98 ms | 2.06 ms | 2.06 ms | 3.44 ms | 24.36 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.34 / 6.16 / 11.30 ms | 1.73 / 6.81 / 12.10 ms | 1.27 / 5.67 / 13.59 ms | 1.72 / 5.41 / 14.04 ms | 2.14 / 5.89 / 12.06 ms | 3.83 / 43.67 / 307.74 ms | 3.79 / 38.79 / 202.17 ms | 1.31 / 44.00 / 258.79 ms | 4.33 / 252.34 / 314.43 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.64 / 1.00 / 2.72 | 0.60 / 0.87 | 0.71 / 0.99 / 2.81 | 9855 |
| 250 | 4 | 13.20 / 17.68 / 17.68 | 0 | 0.60 / 1.02 / 2.09 | 0.58 / 0.86 | 0.80 / 1.28 / 2.07 | 6604 |
| 500 | 3 | 15.43 / 15.43 / 15.43 | 0 | 0.55 / 0.99 / 1.70 | 0.54 / 0.96 | 0.64 / 0.86 / 1.18 | 5670 |
| 1000 | 2 | 7.35 / 7.35 / 7.35 | 0 | 0.64 / 0.77 / 1.16 | 0.64 / 0.74 | 0.86 / 1.09 / 1.18 | 13021 |
| 2000 | 1 | 5.77 / 5.77 / 5.77 | 0 | 0.45 / 1.40 / 1.55 | 0.44 / 1.37 | 0.55 / 1.28 / 1.40 | 5155 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.21 / 2.02 / 4.01 | 1.09 / 1.62 | 2.46 / 4.37 / 4.99 | 13640 |
| 250 | 4 | 16.43 / 27.33 / 27.33 | 0 | 0.95 / 1.90 / 3.87 | 0.87 / 1.63 | 1.43 / 2.11 / 2.12 | 5241 |
| 500 | 3 | 17.08 / 17.08 / 17.08 | 0 | 0.97 / 1.96 / 3.18 | 0.89 / 1.69 | 1.39 / 2.09 / 4.64 | 5808 |
| 1000 | 2 | 13.95 / 13.95 / 13.95 | 0 | 1.21 / 2.46 / 3.87 | 1.14 / 2.29 | 2.62 / 3.16 / 3.72 | 13111 |
| 2000 | 1 | 7.74 / 7.74 / 7.74 | 0 | 0.68 / 2.34 / 4.22 | 0.63 / 2.31 | 0.80 / 1.88 / 2.13 | 5061 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.70 / 1.11 / 2.57 | 0.64 / 0.86 | 1.21 / 1.77 / 2.06 | 13104 |
| 250 | 4 | 15.39 / 17.13 / 17.13 | 0 | 0.60 / 1.09 / 2.21 | 0.57 / 0.87 | 0.81 / 1.02 / 1.16 | 6506 |
| 500 | 3 | 14.21 / 14.21 / 14.21 | 0 | 0.61 / 1.09 / 2.09 | 0.58 / 0.99 | 0.82 / 1.10 / 1.56 | 5530 |
| 1000 | 2 | 8.36 / 8.36 / 8.36 | 0 | 0.67 / 0.95 / 1.66 | 0.63 / 0.78 | 1.06 / 1.38 / 1.42 | 13272 |
| 2000 | 1 | 7.42 / 7.42 / 7.42 | 0 | 0.48 / 2.15 / 2.48 | 0.45 / 2.15 | 0.67 / 2.05 / 2.21 | 5050 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.98 / 2.01 / 4.30 | 0.86 / 1.67 | 2.20 / 4.42 / 4.81 | 9553 |
| 250 | 4 | 17.68 / 18.11 / 18.11 | 0 | 0.85 / 1.79 / 2.70 | 0.76 / 1.50 | 1.27 / 1.85 / 2.04 | 6293 |
| 500 | 3 | 20.89 / 20.89 / 20.89 | 0 | 0.83 / 1.99 / 2.99 | 0.75 / 1.71 | 1.17 / 1.74 / 1.86 | 5683 |
| 1000 | 2 | 11.43 / 11.43 / 11.43 | 0 | 1.06 / 2.45 / 2.97 | 0.94 / 2.09 | 2.88 / 3.89 / 3.91 | 12485 |
| 2000 | 1 | 7.14 / 7.14 / 7.14 | 0 | 0.75 / 2.80 / 3.57 | 0.66 / 2.70 | 1.25 / 2.74 / 2.85 | 5229 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.03 / 2.04 / 4.53 | 0.95 / 1.49 | 1.67 / 2.98 / 4.14 | 9936 |
| 250 | 4 | 18.45 / 21.69 / 21.69 | 0 | 0.96 / 1.73 / 3.87 | 0.90 / 1.52 | 1.06 / 1.84 / 2.13 | 7887 |
| 500 | 3 | 15.12 / 15.12 / 15.12 | 0 | 0.89 / 1.65 / 2.36 | 0.84 / 1.53 | 1.01 / 1.62 / 1.76 | 5505 |
| 1000 | 2 | 10.39 / 10.39 / 10.39 | 0 | 0.93 / 1.29 / 1.75 | 0.92 / 1.19 | 1.74 / 2.31 / 3.02 | 13009 |
| 2000 | 1 | 8.01 / 8.01 / 8.01 | 0 | 0.71 / 1.98 / 2.19 | 0.68 / 1.99 | 0.86 / 1.71 / 1.72 | 5474 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 1.52 / 57.99 | 0.00 / 15.62 | 1.24 / 1.78 / 2.23 | 7654 |
| 250 | 4 | 98.74 / 105.88 / 105.88 | 0 | 0.78 / 1.55 / 64.62 | 0.00 / 15.62 | 0.94 / 1.54 / 1.58 | 5886 |
| 500 | 3 | 93.47 / 93.47 / 93.47 | 0 | 0.69 / 1.53 / 59.07 | 0.00 / 15.62 | 0.95 / 1.48 / 1.61 | 5342 |
| 1000 | 2 | 73.22 / 73.22 / 73.22 | 0 | 0.76 / 1.12 / 57.53 | 0.00 / 15.62 | 1.88 / 2.15 / 2.16 | 12762 |
| 2000 | 1 | 62.10 / 62.10 / 62.10 | 0 | 0.57 / 2.06 / 55.89 | 0.00 / 15.62 | 0.77 / 1.87 / 1.92 | 5384 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.93 / 2.61 / 65.33 | 0.00 / 15.62 | 1.64 / 2.75 / 3.16 | 8758 |
| 250 | 4 | 147.90 / 158.48 / 158.48 | 0 | 0.81 / 1.56 / 64.72 | 0.00 / 15.62 | 0.93 / 1.44 / 1.53 | 5959 |
| 500 | 3 | 83.65 / 83.65 / 83.65 | 0 | 0.66 / 1.35 / 55.18 | 0.00 / 15.62 | 0.86 / 1.12 / 1.26 | 5726 |
| 1000 | 2 | 63.92 / 63.92 / 63.92 | 0 | 0.65 / 0.87 / 53.01 | 0.00 / 15.62 | 1.44 / 1.70 / 1.76 | 13617 |
| 2000 | 1 | 54.48 / 54.48 / 54.48 | 0 | 0.49 / 2.06 / 53.59 | 0.00 / 15.62 | 0.48 / 1.26 / 2.48 | 5262 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.85 / 3.91 / 22.28 | 0.67 / 2.35 | 0.97 / 2.32 / 12.21 | 9524 |
| 250 | 4 | 41.03 / 85.33 / 85.33 | 0 | 0.52 / 2.80 / 17.19 | 0.45 / 1.08 | 0.85 / 3.64 / 6.42 | 5504 |
| 500 | 3 | 29.61 / 29.61 / 29.61 | 0 | 0.65 / 7.95 / 148.92 | 0.53 / 1.27 | 1.44 / 5.89 / 7.45 | 4560 |
| 1000 | 2 | 15.72 / 15.72 / 15.72 | 0 | 1.75 / 13.20 / 22.66 | 0.86 / 2.21 | 9.17 / 14.74 / 14.89 | 12650 |
| 2000 | 1 | 12.50 / 12.50 / 12.50 | 0 | 0.96 / 3.44 / 8.04 | 0.85 / 2.91 | 0.64 / 1.54 / 1.83 | 6008 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.52 / 21.23 / 130.60 | 2.26 / 3.74 | 3.29 / 33.13 / 129.15 | 11848 |
| 250 | 4 | 47.21 / 54.38 / 54.38 | 0 | 2.78 / 49.95 / 251.31 | 2.03 / 5.50 | 6.25 / 127.97 / 158.86 | 5120 |
| 500 | 3 | 222.07 / 222.07 / 222.07 | 2 | 2.96 / 63.92 / 126.75 | 2.22 / 4.99 | 13.30 / 109.57 / 146.26 | 5694 |
| 1000 | 2 | 121.53 / 121.53 / 121.53 | 0 | 3.72 / 32.23 / 124.38 | 2.65 / 4.13 | 4.25 / 67.52 / 185.77 | 13949 |
| 2000 | 1 | 53.86 / 53.86 / 53.86 | 0 | 2.40 / 24.36 / 49.89 | 1.99 / 5.72 | 2.76 / 4.56 / 4.70 | 5251 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 2.28 | 1050.4 | 350.1 | 23.1 / 30.7 | 197.2 / 248.6 | 10.0 / 10.6 | 30.4 / 49.9 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 2.24 | 1073.3 | 357.8 | 26.4 / 31.0 | 205.4 / 268.9 | 11.3 / 12.2 | 31.1 / 49.8 | 92 / 132 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 2.32 | 1033.8 | 344.6 | 33.0 / 38.9 | 227.3 / 278.6 | 13.8 / 15.0 | 31.5 / 49.7 | 184 / 238 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.58 | 523.8 | 174.6 | 16.9 / 24.2 | 153.5 / 297.6 | 6.8 / 7.1 | 20.5 / 39.8 | 52 / 81 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.20 | 571.6 | 190.5 | 19.4 / 25.1 | 162.4 / 269.3 | 7.6 / 8.2 | 23.9 / 39.8 | 91 / 127 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.63 | 426.4 | 142.1 | 24.2 / 33.0 | 118.5 / 267.8 | 9.5 / 10.0 | 17.0 / 49.6 | 191 / 230 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.46 | 538.2 | 179.4 | 22.0 / 27.3 | 154.0 / 189.4 | 10.5 / 11.6 | 26.0 / 39.9 | 51 / 75 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.60 | 522.1 | 174.0 | 25.6 / 32.7 | 155.7 / 206.3 | 11.8 / 13.2 | 25.6 / 39.8 | 100 / 128 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.51 | 532.6 | 177.5 | 32.2 / 41.2 | 168.8 / 225.7 | 14.3 / 16.1 | 27.2 / 49.7 | 194 / 248 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.11 | 470.1 | 156.7 | 15.5 / 23.1 | 179.5 / 278.8 | 6.1 / 6.4 | 24.7 / 39.9 | 52 / 78 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.70 | 510.4 | 170.1 | 18.3 / 23.6 | 191.2 / 269.0 | 7.0 / 7.5 | 26.8 / 49.2 | 97 / 135 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.51 | 532.6 | 177.5 | 22.8 / 27.6 | 206.1 / 308.4 | 8.7 / 9.5 | 28.3 / 49.4 | 181 / 227 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.96 | 402.6 | 134.2 | 15.5 / 23.1 | 124.4 / 276.4 | 5.4 / 5.7 | 15.5 / 29.9 | 50 / 79 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.84 | 624.3 | 208.1 | 18.4 / 24.4 | 187.9 / 259.0 | 6.1 / 6.6 | 24.5 / 49.6 | 98 / 131 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.93 | 610.8 | 203.6 | 22.7 / 31.7 | 190.7 / 259.4 | 7.6 / 8.3 | 24.6 / 39.6 | 194 / 247 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 22.61 | 106.1 | 35.4 | 23.1 / 27.5 | 58.4 / 311.4 | 14.6 / 15.9 | 6.3 / 78.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 26.39 | 91.0 | 30.3 | 27.3 / 30.4 | 49.3 / 295.3 | 15.9 / 16.9 | 5.6 / 76.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 20.38 | 117.7 | 39.2 | 33.1 / 40.1 | 67.1 / 309.6 | 18.5 / 19.7 | 8.1 / 77.5 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 21.02 | 114.2 | 38.1 | 23.6 / 27.1 | 53.7 / 233.9 | 14.8 / 15.8 | 7.6 / 108.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 19.67 | 122.0 | 40.7 | 27.6 / 31.8 | 61.8 / 217.4 | 16.5 / 17.6 | 9.2 / 109.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 21.52 | 111.5 | 37.2 | 35.3 / 42.8 | 57.9 / 248.6 | 20.2 / 21.5 | 7.4 / 109.5 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.75 | 505.1 | 168.4 | 16.2 / 19.1 | 119.1 / 204.8 | 6.8 / 7.6 | 15.6 / 22.8 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.37 | 548.9 | 183.0 | 20.2 / 24.3 | 157.5 / 234.6 | 8.2 / 9.1 | 20.4 / 38.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.45 | 539.4 | 179.8 | 25.5 / 30.7 | 173.0 / 241.5 | 10.9 / 12.2 | 21.4 / 44.7 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 13.57 | 176.9 | 59.0 | 13.3 / 15.6 | 167.1 / 346.4 | 5.9 / 6.7 | 27.5 / 55.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 17.09 | 140.4 | 46.8 | 16.3 / 19.3 | 136.5 / 342.2 | 7.0 / 8.2 | 22.0 / 52.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.54 | 136.8 | 45.6 | 21.9 / 26.2 | 143.2 / 341.1 | 9.2 / 10.0 | 22.7 / 63.6 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
