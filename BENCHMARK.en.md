# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-29 (4942ca6).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 30.54 ms | 112.10 ms | 55.84 ms | 32.21 ms | 90.36 ms | 576.53 ms | 611.60 ms | 144.01 ms | 166.61 ms |
| Warm start (attaching to running server) | 8.59 ms | 8.86 ms | 9.06 ms | 7.45 ms | 7.81 ms | 80.50 ms | 87.64 ms | 19.15 ms | 33.28 ms |
| Total wall time (requests) | 25.6s (3850 req) | 36.7s (3850 req) | 26.4s (3850 req) | 27.6s (3850 req) | 33.3s (3850 req) | 322.4s (3850 req) | 427.5s (3850 req) | 40.0s (3850 req) | 114.5s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 9.62 ms / 0.10% | 14.11 ms / 0.14% | 9.27 ms / 0.09% | 10.70 ms / 0.11% | 12.63 ms / 0.13% | 17.72 ms / 0.18% | 26.49 ms / 0.26% | 8.70 ms / 0.09% | 34.60 ms / 0.35% |
| TUI CPU cost (ms/req / steady-60fps core share) | 3.71 ms / 1.82% | 6.22 ms / 3.26% | 4.79 ms / 2.61% | 4.23 ms / 2.30% | 6.13 ms / 3.53% | 8.07 ms / 2.25% | 12.31 ms / 3.84% | 4.53 ms / 2.34% | 17.40 ms / 9.10% |
| Server burst CPU (avg / peak) | 152.7% / 229.7% | 153.8% / 244.5% | 142.6% / 209.7% | 157.0% / 254.8% | 152.5% / 244.6% | 21.1% / 116.7% | 23.9% / 156.0% | 87.3% / 149.5% | 118.0% / 248.5% |
| Per-process TUI burst CPU (avg / peak) | 21.0% / 45.0% | 22.8% / 54.9% | 28.2% / 55.0% | 20.8% / 50.0% | 26.7% / 54.9% | 3.5% / 38.9% | 3.6% / 54.2% | 17.1% / 31.1% | 19.6% / 75.5% |
| Server RSS (avg / peak) | 43.2 / 80.1 MB | 28.9 / 63.0 MB | 39.5 / 78.6 MB | 27.1 / 62.4 MB | 27.9 / 59.5 MB | 30.5 / 52.1 MB | 27.7 / 44.8 MB | 25.9 / 31.8 MB | 31.4 / 42.1 MB |
| Per-process TUI RSS (avg / peak) | 10.8 / 14.7 MB | 7.6 / 11.3 MB | 9.3 / 13.4 MB | 6.6 / 10.3 MB | 6.7 / 9.5 MB | 13.4 / 19.1 MB | 12.9 / 17.9 MB | 8.7 / 12.9 MB | 8.5 / 29.3 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 6.72 ~ 15.50 ms | 11.16 ~ 24.82 ms | 6.46 ~ 12.18 ms | 5.78 ~ 15.96 ms | 8.18 ~ 15.45 ms | 61.65 ~ 110.16 ms | 77.57 ~ 138.29 ms | 9.54 ~ 31.07 ms | 36.13 ~ 88.76 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.37 ms | 0.57 ms | 0.42 ms | 0.46 ms | 0.66 ms | 0.53 ms | 0.67 ms | 0.46 ms | 1.57 ms |
| Isolated scroll p99 (real terminal writes) | 1.18 ms | 1.89 ms | 1.99 ms | 2.08 ms | 1.96 ms | 3.38 ms | 2.95 ms | 2.15 ms | 5.48 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.32 / 5.52 / 11.81 ms | 1.87 / 5.97 / 14.38 ms | 1.34 / 4.74 / 13.54 ms | 0.89 / 3.69 / 8.02 ms | 1.98 / 6.91 / 12.46 ms | 2.11 / 64.16 / 625.30 ms | 2.09 / 42.10 / 269.01 ms | 1.33 / 21.79 / 171.05 ms | 4.94 / 130.81 / 251.69 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.37 / 0.78 / 1.30 | 0.36 / 0.54 | 0.43 / 0.65 / 1.86 | 8986 |
| 250 | 4 | 15.50 / 15.57 / 15.57 | 0 | 0.42 / 0.87 / 2.15 | 0.40 / 0.60 | 0.56 / 1.40 / 2.04 | 9671 |
| 500 | 3 | 12.37 / 12.37 / 12.37 | 0 | 0.38 / 0.79 / 1.68 | 0.37 / 0.68 | 0.48 / 0.99 / 1.05 | 6292 |
| 1000 | 2 | 6.72 / 6.72 / 6.72 | 0 | 0.44 / 0.87 / 1.44 | 0.42 / 0.82 | 0.61 / 0.94 / 0.95 | 13575 |
| 2000 | 1 | 8.61 / 8.61 / 8.61 | 0 | 0.37 / 1.18 / 1.55 | 0.37 / 1.08 | 0.46 / 0.83 / 1.13 | 4925 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 1.44 / 2.96 | 0.69 / 1.11 | 1.52 / 2.53 / 2.81 | 8840 |
| 250 | 4 | 13.75 / 16.30 / 16.30 | 0 | 0.80 / 1.49 / 3.08 | 0.76 / 1.22 | 1.43 / 2.38 / 2.50 | 12221 |
| 500 | 3 | 24.82 / 24.82 / 24.82 | 0 | 0.65 / 1.35 / 1.87 | 0.61 / 1.29 | 0.91 / 1.69 / 1.88 | 4837 |
| 1000 | 2 | 11.22 / 11.22 / 11.22 | 0 | 0.81 / 1.37 / 2.62 | 0.78 / 1.27 | 1.72 / 2.63 / 2.99 | 13433 |
| 2000 | 1 | 11.16 / 11.16 / 11.16 | 0 | 0.57 / 1.89 / 2.63 | 0.55 / 1.86 | 1.08 / 1.93 / 1.94 | 4680 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.54 / 1.22 / 2.25 | 0.52 / 0.72 | 1.07 / 1.13 / 1.48 | 9518 |
| 250 | 4 | 10.90 / 11.51 / 11.51 | 0 | 0.55 / 1.04 / 1.98 | 0.53 / 0.83 | 0.81 / 1.29 / 1.73 | 9674 |
| 500 | 3 | 12.18 / 12.18 / 12.18 | 0 | 0.51 / 1.11 / 1.62 | 0.49 / 1.03 | 0.69 / 1.24 / 1.66 | 6219 |
| 1000 | 2 | 6.46 / 6.46 / 6.46 | 0 | 0.51 / 1.09 / 1.93 | 0.51 / 1.07 | 0.78 / 1.71 / 1.73 | 12775 |
| 2000 | 1 | 6.51 / 6.51 / 6.51 | 0 | 0.42 / 1.99 / 2.16 | 0.41 / 1.97 | 0.67 / 1.86 / 2.01 | 4974 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.51 / 1.20 / 2.85 | 0.46 / 0.89 | 1.18 / 2.08 / 2.36 | 9509 |
| 250 | 4 | 14.64 / 14.67 / 14.67 | 0 | 0.53 / 1.20 / 4.26 | 0.48 / 0.93 | 1.15 / 2.56 / 2.77 | 11936 |
| 500 | 3 | 15.96 / 15.96 / 15.96 | 0 | 0.50 / 1.14 / 1.36 | 0.46 / 1.10 | 0.80 / 1.25 / 1.45 | 6035 |
| 1000 | 2 | 9.15 / 9.15 / 9.15 | 0 | 0.55 / 1.86 / 2.45 | 0.50 / 1.81 | 0.71 / 2.02 / 2.09 | 9398 |
| 2000 | 1 | 5.78 / 5.78 / 5.78 | 0 | 0.46 / 2.08 / 2.39 | 0.41 / 2.08 | 0.81 / 1.90 / 2.04 | 4904 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 1.27 / 4.44 | 0.69 / 1.13 | 1.20 / 1.74 / 3.23 | 7834 |
| 250 | 4 | 14.88 / 18.28 / 18.28 | 0 | 0.83 / 1.38 / 2.92 | 0.81 / 1.23 | 1.05 / 2.96 / 3.45 | 12349 |
| 500 | 3 | 15.45 / 15.45 / 15.45 | 0 | 0.72 / 1.49 / 1.91 | 0.70 / 1.46 | 1.13 / 1.99 / 2.54 | 5760 |
| 1000 | 2 | 11.71 / 11.71 / 11.71 | 0 | 0.74 / 1.88 / 3.15 | 0.71 / 1.72 | 0.88 / 2.46 / 2.55 | 9892 |
| 2000 | 1 | 8.18 / 8.18 / 8.18 | 0 | 0.66 / 1.96 / 2.26 | 0.63 / 1.94 | 0.70 / 1.54 / 1.89 | 5204 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.46 / 0.86 / 58.06 | 0.00 / 15.62 | 1.35 / 1.69 / 1.93 | 9411 |
| 250 | 4 | 110.16 / 115.39 / 115.39 | 0 | 0.49 / 1.05 / 59.78 | 0.00 / 15.62 | 0.70 / 1.13 / 1.29 | 7217 |
| 500 | 3 | 91.81 / 91.81 / 91.81 | 0 | 0.47 / 1.14 / 57.38 | 0.00 / 15.62 | 0.65 / 1.40 / 1.58 | 5136 |
| 1000 | 2 | 72.25 / 72.25 / 72.25 | 0 | 0.44 / 0.98 / 56.85 | 0.00 / 15.62 | 0.96 / 1.49 / 1.54 | 13134 |
| 2000 | 1 | 61.65 / 61.65 / 61.65 | 0 | 0.53 / 3.38 / 64.61 | 0.00 / 15.62 | 0.64 / 1.57 / 1.65 | 4051 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.75 / 1.30 / 85.32 | 0.00 / 15.62 | 1.54 / 2.77 / 3.04 | 10709 |
| 250 | 4 | 138.29 / 144.88 / 144.88 | 0 | 1.00 / 2.39 / 93.23 | 0.00 / 15.62 | 1.40 / 1.98 / 2.08 | 7864 |
| 500 | 3 | 133.78 / 133.78 / 133.78 | 0 | 0.78 / 1.56 / 69.83 | 0.00 / 15.62 | 0.94 / 1.68 / 2.38 | 5748 |
| 1000 | 2 | 89.79 / 89.79 / 89.79 | 0 | 0.65 / 1.43 / 70.79 | 0.00 / 15.62 | 1.38 / 2.12 / 2.70 | 13248 |
| 2000 | 1 | 77.57 / 77.57 / 77.57 | 0 | 0.67 / 2.95 / 66.46 | 0.00 / 15.62 | 0.62 / 1.13 / 3.44 | 4544 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.60 / 1.80 / 12.26 | 0.50 / 1.47 | 0.82 / 3.40 / 7.01 | 11016 |
| 250 | 4 | 21.01 / 21.93 / 21.93 | 0 | 0.48 / 2.73 / 89.44 | 0.39 / 1.05 | 0.58 / 1.52 / 1.73 | 5409 |
| 500 | 3 | 31.07 / 31.07 / 31.07 | 0 | 0.47 / 1.17 / 6.53 | 0.42 / 1.01 | 0.54 / 0.80 / 1.01 | 5886 |
| 1000 | 2 | 10.49 / 10.49 / 10.49 | 0 | 0.62 / 1.38 / 7.43 | 0.52 / 1.24 | 0.69 / 1.48 / 1.58 | 13681 |
| 2000 | 1 | 9.54 / 9.54 / 9.54 | 0 | 0.46 / 2.15 / 8.42 | 0.34 / 1.57 | 0.44 / 1.50 / 1.51 | 5202 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.00 / 18.26 / 127.33 | 2.10 / 7.69 | 2.50 / 9.05 / 14.53 | 9696 |
| 250 | 4 | 88.76 / 94.40 / 94.40 | 0 | 2.24 / 10.10 / 37.51 | 1.65 / 2.99 | 3.10 / 8.62 / 9.91 | 6329 |
| 500 | 3 | 51.20 / 51.20 / 51.20 | 0 | 2.17 / 8.77 / 134.25 | 1.64 / 3.08 | 2.78 / 46.61 / 72.71 | 5967 |
| 1000 | 2 | 38.75 / 38.75 / 38.75 | 0 | 3.19 / 15.34 / 28.06 | 2.32 / 3.67 | 3.83 / 6.58 / 7.83 | 14083 |
| 2000 | 1 | 36.13 / 36.13 / 36.13 | 0 | 1.57 / 5.48 / 26.52 | 1.33 / 4.96 | 2.61 / 26.06 / 83.70 | 4692 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.79 | 633.3 | 211.1 | 23.9 / 32.1 | 123.2 / 179.3 | 12.8 / 13.5 | 19.6 / 39.9 | 52 / 82 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 3.32 | 722.5 | 240.8 | 28.0 / 36.8 | 140.9 / 189.3 | 14.1 / 14.9 | 22.6 / 49.2 | 100 / 128 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.77 | 502.9 | 167.6 | 36.2 / 44.2 | 108.5 / 227.8 | 16.9 / 17.8 | 17.3 / 39.7 | 187 / 228 | 131 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.42 | 542.6 | 180.9 | 17.2 / 24.5 | 158.8 / 287.4 | 9.3 / 9.8 | 23.1 / 39.7 | 52 / 81 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.19 | 572.8 | 190.9 | 19.8 / 25.4 | 170.9 / 278.1 | 10.1 / 10.7 | 25.4 / 49.8 | 95 / 135 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 3.87 | 619.9 | 206.6 | 24.9 / 30.0 | 186.0 / 246.9 | 11.7 / 12.6 | 27.2 / 49.7 | 190 / 242 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.58 | 669.6 | 223.2 | 22.9 / 29.0 | 159.1 / 208.5 | 12.7 / 13.9 | 28.7 / 39.9 | 52 / 78 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.11 | 584.3 | 194.8 | 26.7 / 30.8 | 144.5 / 209.3 | 14.2 / 15.5 | 24.8 / 49.4 | 98 / 130 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 3.39 | 707.1 | 235.7 | 33.4 / 40.3 | 183.0 / 246.6 | 16.4 / 18.3 | 30.6 / 49.6 | 189 / 241 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.65 | 658.1 | 219.4 | 16.2 / 23.7 | 153.4 / 317.4 | 8.5 / 9.1 | 19.4 / 49.8 | 52 / 80 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 3.54 | 678.6 | 226.2 | 18.8 / 23.9 | 159.5 / 298.4 | 9.3 / 10.0 | 19.9 / 29.9 | 97 / 127 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 3.39 | 707.2 | 235.7 | 24.0 / 30.9 | 174.3 / 317.8 | 11.2 / 12.1 | 21.4 / 39.8 | 184 / 231 | 131 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 6.31 | 380.6 | 126.9 | 16.3 / 23.6 | 118.0 / 239.0 | 7.7 / 8.0 | 15.1 / 59.8 | 52 / 80 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.15 | 578.5 | 192.8 | 19.0 / 24.6 | 165.5 / 218.6 | 8.3 / 8.9 | 21.5 / 39.9 | 99 / 139 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.25 | 564.7 | 188.2 | 23.2 / 28.5 | 179.5 / 256.8 | 9.9 / 10.6 | 23.8 / 49.7 | 186 / 236 | 131 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 27.12 | 88.5 | 29.5 | 23.8 / 28.5 | 50.1 / 224.3 | 16.5 / 17.7 | 6.0 / 93.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 20.50 | 117.1 | 39.0 | 27.3 / 31.3 | 69.0 / 321.6 | 17.8 / 19.0 | 8.7 / 92.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 20.92 | 114.7 | 38.2 | 34.0 / 40.8 | 70.2 / 310.8 | 20.4 / 21.9 | 7.1 / 93.6 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 28.57 | 84.0 | 28.0 | 23.3 / 26.7 | 73.2 / 312.3 | 15.8 / 16.8 | 9.9 / 109.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 26.22 | 91.5 | 30.5 | 27.0 / 31.6 | 83.4 / 425.9 | 17.4 / 18.5 | 11.7 / 109.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 23.78 | 100.9 | 33.6 | 34.6 / 41.0 | 94.6 / 354.7 | 21.0 / 22.4 | 13.4 / 109.5 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.55 | 528.0 | 176.0 | 16.5 / 19.1 | 113.0 / 237.8 | 9.3 / 10.2 | 15.2 / 25.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 3.80 | 631.3 | 210.4 | 21.5 / 25.5 | 145.4 / 196.1 | 10.0 / 11.1 | 20.1 / 34.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.12 | 582.8 | 194.3 | 26.0 / 31.5 | 171.2 / 214.6 | 12.6 / 14.0 | 22.2 / 40.2 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 15.96 | 150.4 | 50.1 | 14.1 / 15.9 | 144.5 / 313.2 | 8.0 / 8.7 | 23.6 / 65.1 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 17.75 | 135.2 | 45.1 | 17.6 / 20.8 | 138.3 / 335.7 | 8.8 / 9.5 | 22.7 / 90.2 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 11.42 | 210.2 | 70.1 | 22.3 / 26.3 | 152.2 / 348.5 | 10.4 / 11.2 | 25.6 / 57.7 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
