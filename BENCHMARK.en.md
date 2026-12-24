# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-24 (00589d5).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 32.05 ms | 31.09 ms | 39.39 ms | 152.79 ms | 252.66 ms | 2427.54 ms | 1070.77 ms | 126.12 ms | 156.08 ms |
| Warm start (attaching to running server) | 8.86 ms | 8.27 ms | 10.07 ms | 8.71 ms | 9.32 ms | 139.92 ms | 100.71 ms | 40.51 ms | 36.42 ms |
| Total wall time (requests) | 34.8s (3850 req) | 36.6s (3850 req) | 32.4s (3850 req) | 39.2s (3850 req) | 53.1s (3850 req) | 308.7s (3850 req) | 396.2s (3850 req) | 48.8s (3850 req) | 120.7s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 13.98 ms / 0.14% | 14.90 ms / 0.15% | 12.88 ms / 0.13% | 16.73 ms / 0.17% | 21.68 ms / 0.22% | 21.42 ms / 0.21% | 31.56 ms / 0.32% | 11.72 ms / 0.12% | 38.91 ms / 0.39% |
| TUI CPU cost (ms/req / steady-60fps core share) | 6.17 ms / 3.08% | 7.69 ms / 4.02% | 6.14 ms / 2.79% | 7.29 ms / 3.38% | 12.42 ms / 7.47% | 9.74 ms / 3.18% | 14.60 ms / 4.99% | 6.07 ms / 2.81% | 19.22 ms / 8.94% |
| Server burst CPU (avg / peak) | 160.8% / 238.9% | 162.6% / 249.6% | 159.6% / 214.7% | 171.0% / 249.3% | 162.0% / 259.0% | 26.9% / 231.1% | 30.6% / 225.9% | 95.3% / 147.3% | 125.2% / 231.2% |
| Per-process TUI burst CPU (avg / peak) | 23.5% / 50.0% | 25.3% / 50.0% | 26.2% / 50.0% | 23.2% / 50.0% | 29.9% / 69.9% | 3.5% / 54.8% | 4.0% / 47.0% | 18.6% / 35.6% | 21.2% / 98.1% |
| Server RSS (avg / peak) | 40.4 / 71.9 MB | 26.8 / 58.3 MB | 39.9 / 75.0 MB | 25.5 / 56.4 MB | 27.5 / 57.1 MB | 29.8 / 45.0 MB | 26.3 / 42.6 MB | 23.2 / 28.8 MB | 31.3 / 46.7 MB |
| Per-process TUI RSS (avg / peak) | 10.5 / 19.1 MB | 7.6 / 10.6 MB | 9.3 / 29.1 MB | 6.6 / 22.5 MB | 6.5 / 9.1 MB | 13.1 / 18.0 MB | 13.2 / 17.5 MB | 8.0 / 12.6 MB | 8.1 / 21.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 8.26 ~ 17.52 ms | 7.68 ~ 17.97 ms | 6.57 ~ 19.75 ms | 7.75 ~ 26.02 ms | 10.96 ~ 26.77 ms | 58.23 ~ 99.52 ms | 76.78 ~ 134.98 ms | 9.58 ~ 50.45 ms | 40.46 ~ 110.86 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.51 ms | 0.57 ms | 0.44 ms | 0.69 ms | 1.22 ms | 0.48 ms | 0.78 ms | 0.96 ms | 1.77 ms |
| Isolated scroll p99 (real terminal writes) | 1.61 ms | 2.19 ms | 2.10 ms | 2.64 ms | 3.27 ms | 2.36 ms | 2.91 ms | 4.26 ms | 5.58 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.97 / 7.28 / 14.83 ms | 1.78 / 5.46 / 13.30 ms | 1.15 / 6.13 / 12.31 ms | 1.44 / 4.38 / 17.75 ms | 3.98 / 10.30 / 16.70 ms | 4.11 / 42.58 / 200.86 ms | 8.27 / 64.12 / 286.97 ms | 1.32 / 40.92 / 251.40 ms | 3.46 / 192.48 / 383.16 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.83 / 1.64 / 4.04 | 0.75 / 0.98 | 0.93 / 1.56 / 2.28 | 12478 |
| 250 | 4 | 17.52 / 18.45 / 18.45 | 0 | 0.63 / 1.12 / 2.63 | 0.61 / 0.92 | 0.85 / 1.08 / 2.27 | 5894 |
| 500 | 3 | 15.39 / 15.39 / 15.39 | 0 | 0.61 / 1.12 / 2.01 | 0.60 / 0.92 | 0.80 / 1.29 / 1.77 | 5968 |
| 1000 | 2 | 8.73 / 8.73 / 8.73 | 0 | 0.72 / 1.17 / 2.31 | 0.66 / 0.93 | 0.96 / 1.11 / 1.16 | 13679 |
| 2000 | 1 | 8.26 / 8.26 / 8.26 | 0 | 0.51 / 1.61 / 2.45 | 0.50 / 1.60 | 0.78 / 1.70 / 2.35 | 5281 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.22 / 2.32 / 4.58 | 1.10 / 1.58 | 2.64 / 3.73 / 4.04 | 13672 |
| 250 | 4 | 14.82 / 17.17 / 17.17 | 0 | 0.88 / 1.60 / 3.10 | 0.80 / 1.38 | 1.34 / 1.88 / 3.31 | 6204 |
| 500 | 3 | 17.97 / 17.97 / 17.97 | 0 | 0.78 / 1.65 / 2.31 | 0.73 / 1.44 | 1.05 / 1.69 / 3.29 | 5765 |
| 1000 | 2 | 10.83 / 10.83 / 10.83 | 0 | 0.97 / 1.35 / 2.57 | 0.93 / 1.11 | 2.38 / 2.91 / 3.02 | 13496 |
| 2000 | 1 | 7.68 / 7.68 / 7.68 | 0 | 0.57 / 2.19 / 2.33 | 0.56 / 2.19 | 0.76 / 1.84 / 1.99 | 4871 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.67 / 1.13 / 2.78 | 0.60 / 0.83 | 1.50 / 2.07 / 2.65 | 10542 |
| 250 | 4 | 19.75 / 20.45 / 20.45 | 0 | 0.59 / 0.94 / 1.89 | 0.56 / 0.84 | 0.86 / 1.17 / 1.24 | 6373 |
| 500 | 3 | 15.54 / 15.54 / 15.54 | 0 | 0.55 / 0.91 / 2.51 | 0.53 / 0.80 | 0.69 / 1.04 / 3.75 | 5345 |
| 1000 | 2 | 10.67 / 10.67 / 10.67 | 0 | 0.55 / 1.09 / 3.46 | 0.54 / 0.79 | 0.68 / 1.03 / 1.16 | 6990 |
| 2000 | 1 | 6.57 / 6.57 / 6.57 | 0 | 0.44 / 2.10 / 2.16 | 0.42 / 2.10 | 0.52 / 1.82 / 1.89 | 5177 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.88 / 1.42 / 2.93 | 0.77 / 1.16 | 2.15 / 4.79 / 5.21 | 11495 |
| 250 | 4 | 17.00 / 19.65 / 19.65 | 0 | 0.76 / 1.56 / 3.36 | 0.67 / 1.27 | 1.50 / 2.14 / 2.38 | 5955 |
| 500 | 3 | 26.02 / 26.02 / 26.02 | 0 | 0.75 / 1.51 / 2.30 | 0.67 / 1.35 | 1.08 / 1.66 / 1.87 | 5633 |
| 1000 | 2 | 11.07 / 11.07 / 11.07 | 0 | 0.64 / 1.05 / 3.01 | 0.58 / 0.83 | 2.05 / 3.42 / 3.93 | 14006 |
| 2000 | 1 | 7.75 / 7.75 / 7.75 | 0 | 0.69 / 2.64 / 2.75 | 0.61 / 2.65 | 1.50 / 2.54 / 2.60 | 5276 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.02 / 2.93 / 6.17 | 1.97 / 2.39 | 3.65 / 5.88 / 7.12 | 12614 |
| 250 | 4 | 24.17 / 31.84 / 31.84 | 0 | 1.49 / 2.38 / 3.09 | 1.43 / 2.16 | 1.89 / 2.59 / 2.79 | 5717 |
| 500 | 3 | 26.77 / 26.77 / 26.77 | 0 | 1.43 / 2.35 / 3.56 | 1.39 / 2.13 | 1.78 / 2.41 / 3.02 | 5283 |
| 1000 | 2 | 15.29 / 15.29 / 15.29 | 0 | 1.32 / 2.06 / 3.15 | 1.30 / 1.89 | 1.44 / 2.13 / 2.21 | 12599 |
| 2000 | 1 | 10.96 / 10.96 / 10.96 | 0 | 1.22 / 3.27 / 3.49 | 1.19 / 3.24 | 1.88 / 3.23 / 3.28 | 5373 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 2.34 / 68.25 | 0.00 / 15.62 | 1.59 / 2.27 / 23.54 | 7162 |
| 250 | 4 | 99.52 / 101.75 / 101.75 | 0 | 0.69 / 1.19 / 60.04 | 0.00 / 15.62 | 0.88 / 1.65 / 1.94 | 5801 |
| 500 | 3 | 88.12 / 88.12 / 88.12 | 0 | 0.67 / 1.30 / 54.26 | 0.00 / 15.62 | 0.94 / 1.37 / 1.48 | 5321 |
| 1000 | 2 | 74.91 / 74.91 / 74.91 | 0 | 0.75 / 1.00 / 54.32 | 0.00 / 15.62 | 1.54 / 1.84 / 1.84 | 13724 |
| 2000 | 1 | 58.23 / 58.23 / 58.23 | 0 | 0.48 / 2.36 / 53.65 | 0.00 / 15.62 | 0.81 / 1.44 / 1.45 | 5339 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.06 / 1.71 / 67.81 | 0.00 / 15.62 | 1.41 / 2.31 / 3.09 | 9318 |
| 250 | 4 | 134.98 / 135.16 / 135.16 | 0 | 1.02 / 1.83 / 78.07 | 0.00 / 15.62 | 1.35 / 2.17 / 2.40 | 5815 |
| 500 | 3 | 121.01 / 121.01 / 121.01 | 0 | 1.03 / 1.74 / 76.11 | 0.00 / 15.62 | 1.45 / 2.31 / 2.45 | 5752 |
| 1000 | 2 | 89.03 / 89.03 / 89.03 | 0 | 1.10 / 1.45 / 72.46 | 0.00 / 15.62 | 3.26 / 4.00 / 4.06 | 13345 |
| 2000 | 1 | 76.78 / 76.78 / 76.78 | 0 | 0.78 / 2.91 / 72.43 | 0.00 / 15.62 | 1.18 / 2.93 / 2.98 | 5122 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.76 / 2.44 / 8.65 | 0.60 / 1.57 | 1.27 / 3.51 / 7.26 | 11907 |
| 250 | 4 | 31.87 / 33.10 / 33.10 | 0 | 0.55 / 3.70 / 14.53 | 0.46 / 1.23 | 1.13 / 20.09 / 25.34 | 6255 |
| 500 | 3 | 26.75 / 26.75 / 26.75 | 0 | 0.60 / 3.67 / 16.59 | 0.45 / 1.18 | 1.34 / 7.71 / 8.03 | 5135 |
| 1000 | 2 | 50.45 / 50.45 / 50.45 | 0 | 0.74 / 6.21 / 14.50 | 0.61 / 1.44 | 4.68 / 7.95 / 9.46 | 14070 |
| 2000 | 1 | 9.58 / 9.58 / 9.58 | 0 | 0.96 / 4.26 / 10.88 | 0.86 / 4.00 | 1.26 / 3.62 / 4.20 | 5167 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.49 / 15.32 / 97.62 | 2.25 / 3.16 | 3.82 / 11.90 / 69.84 | 11356 |
| 250 | 4 | 53.15 / 73.43 / 73.43 | 0 | 2.02 / 26.38 / 148.67 | 1.53 / 3.11 | 3.41 / 70.49 / 155.86 | 5478 |
| 500 | 3 | 110.86 / 110.86 / 110.86 | 0 | 2.11 / 20.58 / 139.55 | 1.56 / 3.09 | 4.23 / 45.55 / 67.65 | 5328 |
| 1000 | 2 | 43.84 / 43.84 / 43.84 | 0 | 4.29 / 90.34 / 131.38 | 2.88 / 10.70 | 3.44 / 47.11 / 88.03 | 12836 |
| 2000 | 1 | 40.46 / 40.46 / 40.46 | 0 | 1.77 / 5.58 / 51.19 | 1.47 / 5.29 | 3.69 / 5.51 / 32.10 | 4981 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.36 | 326.0 | 108.7 | 23.0 / 28.7 | 85.6 / 187.6 | 10.5 / 10.9 | 13.4 / 39.9 | 52 / 77 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.59 | 429.3 | 143.1 | 27.3 / 30.2 | 114.0 / 209.1 | 12.0 / 12.5 | 17.9 / 49.6 | 97 / 129 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.55 | 432.4 | 144.1 | 33.0 / 41.6 | 117.7 / 195.1 | 14.2 / 15.2 | 18.4 / 29.8 | 190 / 212 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.19 | 572.9 | 191.0 | 16.6 / 24.0 | 159.1 / 278.5 | 7.0 / 7.4 | 20.1 / 29.9 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.18 | 573.6 | 191.2 | 19.3 / 24.7 | 151.1 / 266.5 | 7.9 / 8.4 | 20.8 / 39.7 | 97 / 127 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.59 | 668.0 | 222.7 | 24.1 / 30.2 | 161.7 / 247.6 | 9.5 / 10.3 | 23.6 / 39.7 | 190 / 225 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.19 | 572.6 | 190.9 | 22.1 / 27.2 | 158.0 / 199.4 | 10.2 / 11.3 | 27.2 / 39.9 | 51 / 76 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.03 | 595.6 | 198.5 | 25.8 / 32.0 | 169.4 / 219.0 | 11.5 / 13.0 | 28.5 / 49.2 | 98 / 130 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.82 | 627.7 | 209.2 | 32.1 / 39.6 | 179.4 / 246.7 | 13.9 / 15.8 | 30.2 / 49.5 | 190 / 227 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.09 | 471.3 | 157.1 | 15.7 / 23.2 | 179.0 / 288.5 | 6.2 / 6.6 | 25.0 / 39.7 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.83 | 497.2 | 165.7 | 18.0 / 23.2 | 183.3 / 288.0 | 7.1 / 7.6 | 25.7 / 49.6 | 95 / 134 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.08 | 472.3 | 157.4 | 22.4 / 29.8 | 181.5 / 298.2 | 8.9 / 9.7 | 25.9 / 59.6 | 191 / 223 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.51 | 435.8 | 145.3 | 15.7 / 23.4 | 170.3 / 308.2 | 5.5 / 5.8 | 23.7 / 49.8 | 51 / 74 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.13 | 468.2 | 156.1 | 18.1 / 23.6 | 184.6 / 347.1 | 6.3 / 6.7 | 24.0 / 39.8 | 96 / 123 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.57 | 524.6 | 174.9 | 22.9 / 30.2 | 200.9 / 289.3 | 7.8 / 8.5 | 27.0 / 49.5 | 184 / 218 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 26.99 | 88.9 | 29.6 | 23.3 / 27.3 | 47.4 / 295.7 | 14.5 / 15.5 | 5.3 / 62.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 32.93 | 72.9 | 24.3 | 27.6 / 30.7 | 40.7 / 274.9 | 16.0 / 16.9 | 4.9 / 77.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 27.84 | 86.2 | 28.7 | 32.8 / 39.2 | 48.0 / 295.5 | 18.1 / 19.4 | 4.4 / 91.4 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 18.94 | 126.7 | 42.2 | 22.8 / 26.5 | 110.4 / 322.7 | 14.7 / 15.7 | 14.0 / 109.8 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 17.96 | 133.6 | 44.5 | 26.4 / 31.8 | 116.2 / 358.3 | 15.9 / 17.1 | 13.4 / 108.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.17 | 139.8 | 46.6 | 33.8 / 41.6 | 121.3 / 383.4 | 19.2 / 21.1 | 14.4 / 108.5 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.13 | 467.5 | 155.8 | 16.4 / 19.5 | 127.5 / 257.6 | 6.9 / 8.0 | 16.9 / 28.9 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.01 | 598.2 | 199.4 | 20.0 / 24.3 | 148.9 / 253.4 | 8.7 / 9.7 | 20.7 / 32.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.53 | 530.3 | 176.8 | 25.6 / 30.6 | 160.2 / 213.2 | 11.0 / 12.1 | 21.3 / 35.0 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 14.19 | 169.2 | 56.4 | 13.7 / 15.5 | 146.3 / 314.5 | 6.1 / 6.7 | 24.3 / 51.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 14.85 | 161.6 | 53.9 | 16.5 / 19.7 | 134.9 / 312.3 | 6.9 / 7.9 | 22.7 / 49.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 11.50 | 208.8 | 69.6 | 22.5 / 27.6 | 176.1 / 355.6 | 9.2 / 10.4 | 29.7 / 66.1 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
