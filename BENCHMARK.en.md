# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-24 (69fa84c).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 38.97 ms | 31.75 ms | 34.53 ms | 176.59 ms | 34.28 ms | 642.34 ms | 667.28 ms | 82.72 ms | 136.98 ms |
| Warm start (attaching to running server) | 9.64 ms | 9.58 ms | 9.24 ms | 8.31 ms | 7.79 ms | 98.95 ms | 100.68 ms | 26.35 ms | 29.19 ms |
| Total wall time (requests) | 38.5s (3850 req) | 55.7s (3850 req) | 29.6s (3850 req) | 39.2s (3850 req) | 36.5s (3850 req) | 277.0s (3850 req) | 399.7s (3850 req) | 50.1s (3850 req) | 96.5s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 15.44 ms / 0.15% | 22.74 ms / 0.23% | 11.20 ms / 0.11% | 15.57 ms / 0.16% | 14.76 ms / 0.15% | 19.31 ms / 0.19% | 31.34 ms / 0.31% | 12.41 ms / 0.12% | 31.49 ms / 0.31% |
| TUI CPU cost (ms/req / steady-60fps core share) | 8.36 ms / 4.29% | 10.96 ms / 5.47% | 5.76 ms / 2.92% | 7.72 ms / 3.90% | 7.51 ms / 4.36% | 8.71 ms / 2.89% | 15.13 ms / 5.30% | 6.67 ms / 3.16% | 16.28 ms / 8.07% |
| Server burst CPU (avg / peak) | 160.3% / 239.6% | 161.0% / 256.8% | 152.7% / 214.7% | 159.1% / 244.6% | 161.9% / 244.6% | 26.9% / 202.8% | 30.1% / 199.0% | 98.0% / 154.4% | 127.5% / 234.3% |
| Per-process TUI burst CPU (avg / peak) | 29.3% / 59.9% | 21.6% / 55.0% | 27.7% / 50.0% | 23.7% / 54.9% | 27.0% / 50.0% | 3.4% / 39.0% | 4.1% / 54.4% | 17.5% / 32.4% | 20.9% / 54.2% |
| Server RSS (avg / peak) | 40.1 / 72.8 MB | 27.9 / 61.4 MB | 38.2 / 73.8 MB | 24.7 / 57.5 MB | 25.3 / 57.4 MB | 32.1 / 47.6 MB | 26.5 / 43.4 MB | 24.7 / 29.3 MB | 30.9 / 46.2 MB |
| Per-process TUI RSS (avg / peak) | 10.8 / 26.9 MB | 7.6 / 16.9 MB | 9.3 / 32.5 MB | 6.6 / 15.4 MB | 6.6 / 13.4 MB | 13.1 / 18.5 MB | 13.3 / 17.4 MB | 7.7 / 11.9 MB | 8.4 / 30.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 1.60% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 7.15 ~ 22.56 ms | 11.76 ~ 28.59 ms | 6.92 ~ 13.10 ms | 7.69 ~ 20.38 ms | 7.71 ~ 26.17 ms | 61.54 ~ 85.20 ms | 81.89 ~ 138.26 ms | 15.73 ~ 43.39 ms | 33.59 ~ 57.88 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.75 ms | 0.86 ms | 0.48 ms | 0.81 ms | 0.76 ms | 0.41 ms | 0.89 ms | 0.60 ms | 1.86 ms |
| Isolated scroll p99 (real terminal writes) | 2.18 ms | 3.10 ms | 2.12 ms | 2.71 ms | 2.22 ms | 2.12 ms | 3.02 ms | 2.53 ms | 12.64 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 2.24 / 8.29 / 26.57 ms | 2.79 / 8.64 / 18.95 ms | 1.38 / 6.19 / 9.06 ms | 1.67 / 4.80 / 8.75 ms | 2.09 / 7.13 / 11.84 ms | 4.12 / 33.73 / 135.23 ms | 5.60 / 57.82 / 595.18 ms | 1.15 / 29.79 / 224.97 ms | 2.84 / 135.94 / 272.38 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.08 / 1.51 / 2.78 | 1.01 / 1.29 | 1.51 / 1.93 / 2.01 | 10465 |
| 250 | 4 | 21.09 / 21.40 / 21.40 | 0 | 0.95 / 1.90 / 3.88 | 0.89 / 1.38 | 1.19 / 1.84 / 2.31 | 8154 |
| 500 | 3 | 22.56 / 22.56 / 22.56 | 0 | 0.88 / 1.61 / 2.15 | 0.87 / 1.53 | 0.84 / 1.37 / 1.55 | 5556 |
| 1000 | 2 | 11.17 / 11.17 / 11.17 | 0 | 0.68 / 1.21 / 3.92 | 0.68 / 1.17 | 1.00 / 1.52 / 1.53 | 12900 |
| 2000 | 1 | 7.15 / 7.15 / 7.15 | 0 | 0.75 / 2.18 / 2.51 | 0.74 / 2.18 | 1.15 / 2.56 / 2.64 | 5496 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.41 / 2.59 / 6.05 | 1.29 / 2.09 | 2.51 / 3.08 / 3.50 | 10903 |
| 250 | 4 | 28.43 / 28.46 / 28.46 | 0 | 1.38 / 2.92 / 5.22 | 1.27 / 2.58 | 2.68 / 4.98 / 5.49 | 6432 |
| 500 | 3 | 28.59 / 28.59 / 28.59 | 0 | 1.24 / 2.87 / 4.43 | 1.16 / 2.47 | 1.74 / 3.14 / 3.64 | 5314 |
| 1000 | 2 | 17.61 / 17.61 / 17.61 | 0 | 1.15 / 3.01 / 5.91 | 1.08 / 2.90 | 1.30 / 2.00 / 2.09 | 5929 |
| 2000 | 1 | 11.76 / 11.76 / 11.76 | 0 | 0.86 / 3.10 / 3.61 | 0.82 / 3.10 | 1.93 / 3.32 / 3.49 | 4849 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.69 / 1.23 / 2.82 | 0.63 / 0.83 | 1.18 / 1.83 / 2.29 | 10962 |
| 250 | 4 | 11.46 / 14.38 / 14.38 | 0 | 0.55 / 0.92 / 2.35 | 0.53 / 0.81 | 0.66 / 0.80 / 0.83 | 5619 |
| 500 | 3 | 13.10 / 13.10 / 13.10 | 0 | 0.59 / 1.08 / 2.22 | 0.57 / 0.97 | 0.68 / 0.76 / 1.05 | 6017 |
| 1000 | 2 | 7.35 / 7.35 / 7.35 | 0 | 0.65 / 1.05 / 1.84 | 0.62 / 0.90 | 1.07 / 1.41 / 1.44 | 13072 |
| 2000 | 1 | 6.92 / 6.92 / 6.92 | 0 | 0.48 / 2.12 / 2.42 | 0.45 / 2.12 | 0.56 / 1.91 / 1.98 | 5302 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.90 / 2.06 / 4.53 | 0.79 / 1.57 | 2.04 / 3.99 / 4.74 | 11456 |
| 250 | 4 | 16.18 / 18.01 / 18.01 | 0 | 0.92 / 2.22 / 4.57 | 0.82 / 1.87 | 1.57 / 2.16 / 2.34 | 6340 |
| 500 | 3 | 20.38 / 20.38 / 20.38 | 0 | 0.87 / 2.13 / 3.79 | 0.78 / 1.93 | 1.21 / 2.24 / 2.44 | 5727 |
| 1000 | 2 | 9.85 / 9.85 / 9.85 | 0 | 1.08 / 2.25 / 3.81 | 0.96 / 1.90 | 2.98 / 3.31 / 3.52 | 12497 |
| 2000 | 1 | 7.69 / 7.69 / 7.69 | 0 | 0.81 / 2.71 / 2.90 | 0.72 / 2.70 | 1.57 / 2.64 / 2.65 | 5470 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.02 / 1.68 / 4.08 | 0.97 / 1.36 | 1.95 / 3.50 / 3.87 | 13406 |
| 250 | 4 | 20.25 / 20.61 / 20.61 | 0 | 0.97 / 1.70 / 3.57 | 0.91 / 1.47 | 1.22 / 1.82 / 2.15 | 6567 |
| 500 | 3 | 26.17 / 26.17 / 26.17 | 0 | 0.93 / 1.88 / 4.14 | 0.89 / 1.69 | 1.04 / 1.50 / 1.65 | 5681 |
| 1000 | 2 | 9.94 / 9.94 / 9.94 | 0 | 1.03 / 1.35 / 2.59 | 1.01 / 1.27 | 1.90 / 3.20 / 3.39 | 12683 |
| 2000 | 1 | 7.71 / 7.71 / 7.71 | 0 | 0.76 / 2.22 / 2.62 | 0.73 / 2.22 | 1.07 / 3.85 / 4.28 | 5216 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.59 / 1.19 / 68.19 | 0.00 / 15.62 | 0.81 / 1.09 / 1.24 | 8119 |
| 250 | 4 | 85.20 / 87.33 / 87.33 | 0 | 0.66 / 1.33 / 58.64 | 0.00 / 15.62 | 0.80 / 1.86 / 1.95 | 5699 |
| 500 | 3 | 79.87 / 79.87 / 79.87 | 0 | 0.61 / 1.35 / 58.12 | 0.00 / 15.62 | 0.72 / 1.05 / 1.45 | 5499 |
| 1000 | 2 | 66.80 / 66.80 / 66.80 | 0 | 0.64 / 1.45 / 53.23 | 0.00 / 15.62 | 1.55 / 1.93 / 2.01 | 13789 |
| 2000 | 1 | 61.54 / 61.54 / 61.54 | 0 | 0.41 / 2.12 / 56.17 | 0.00 / 15.62 | 0.58 / 1.90 / 1.97 | 4919 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.29 / 6.07 / 94.03 | 0.00 / 15.62 | 1.90 / 6.34 / 7.02 | 8269 |
| 250 | 4 | 138.26 / 138.47 / 138.47 | 0 | 1.12 / 2.13 / 72.52 | 0.00 / 15.62 | 1.40 / 2.23 / 2.41 | 6013 |
| 500 | 3 | 118.93 / 118.93 / 118.93 | 0 | 1.11 / 2.10 / 72.85 | 0.00 / 15.62 | 1.37 / 1.77 / 2.53 | 5700 |
| 1000 | 2 | 92.01 / 92.01 / 92.01 | 0 | 1.20 / 7.99 / 114.01 | 0.00 / 15.62 | 1.40 / 2.38 / 2.75 | 9388 |
| 2000 | 1 | 81.89 / 81.89 / 81.89 | 0 | 0.89 / 3.02 / 69.00 | 0.00 / 15.62 | 0.71 / 1.86 / 3.34 | 5458 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.74 / 2.33 / 24.65 | 0.60 / 1.66 | 1.08 / 1.99 / 2.56 | 9928 |
| 250 | 4 | 43.39 / 45.57 / 45.57 | 0 | 0.64 / 3.23 / 45.82 | 0.53 / 1.44 | 0.73 / 7.01 / 8.00 | 5483 |
| 500 | 3 | 29.80 / 29.80 / 29.80 | 0 | 0.89 / 7.67 / 13.00 | 0.69 / 1.66 | 2.10 / 9.58 / 12.42 | 5982 |
| 1000 | 2 | 15.73 / 15.73 / 15.73 | 0 | 3.73 / 11.98 / 22.81 | 1.07 / 2.69 | 8.08 / 18.10 / 25.29 | 12646 |
| 2000 | 1 | 27.65 / 27.65 / 27.65 | 0 | 0.60 / 2.53 / 6.93 | 0.54 / 2.12 | 0.44 / 1.51 / 1.53 | 5188 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.01 / 8.61 / 127.11 | 1.99 / 2.92 | 3.08 / 14.16 / 115.00 | 10891 |
| 250 | 4 | 49.97 / 55.30 / 55.30 | 0 | 1.99 / 16.88 / 125.93 | 1.49 / 2.68 | 3.84 / 60.74 / 128.31 | 5446 |
| 500 | 3 | 57.88 / 57.88 / 57.88 | 0 | 2.12 / 16.91 / 125.81 | 1.57 / 2.87 | 5.84 / 44.34 / 74.30 | 5436 |
| 1000 | 2 | 49.12 / 49.12 / 49.12 | 0 | 3.19 / 22.73 / 126.66 | 2.12 / 2.88 | 2.47 / 49.63 / 49.89 | 13834 |
| 2000 | 1 | 33.59 / 33.59 / 33.59 | 0 | 1.86 / 12.64 / 65.03 | 1.47 / 4.54 | 2.51 / 4.92 / 5.34 | 5157 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.93 | 611.0 | 203.7 | 23.2 / 29.4 | 192.2 / 248.7 | 10.3 / 10.8 | 32.3 / 59.8 | 51 / 76 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.95 | 607.3 | 202.4 | 26.4 / 30.4 | 199.8 / 259.2 | 11.5 / 12.1 | 32.2 / 59.3 | 97 / 125 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.03 | 596.3 | 198.8 | 33.2 / 39.6 | 215.2 / 278.1 | 13.9 / 14.9 | 32.9 / 49.7 | 189 / 222 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.66 | 277.0 | 92.3 | 16.3 / 23.9 | 139.2 / 287.9 | 7.0 / 7.5 | 17.1 / 49.3 | 51 / 75 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 6.16 | 389.5 | 129.8 | 19.7 / 25.3 | 185.9 / 308.2 | 7.8 / 8.3 | 23.9 / 59.7 | 98 / 131 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.96 | 403.0 | 134.3 | 23.8 / 30.2 | 196.1 / 324.6 | 9.5 / 10.3 | 24.4 / 49.1 | 186 / 234 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.36 | 551.0 | 183.7 | 21.7 / 27.6 | 137.5 / 169.5 | 10.5 / 11.6 | 23.6 / 39.8 | 52 / 80 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.85 | 495.0 | 165.0 | 24.9 / 29.2 | 130.9 / 189.2 | 11.8 / 13.2 | 22.0 / 49.7 | 96 / 123 | 66 / 106 |
| 64 | 800 | 2400 | 800 | 0 | 4.24 | 566.4 | 188.8 | 32.2 / 41.5 | 159.3 / 208.8 | 14.3 / 16.1 | 26.6 / 39.8 | 192 / 236 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.62 | 427.3 | 142.4 | 15.4 / 23.1 | 156.8 / 248.7 | 6.2 / 6.7 | 22.0 / 39.8 | 52 / 81 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.22 | 459.6 | 153.2 | 18.2 / 23.8 | 170.0 / 259.4 | 7.1 / 7.6 | 23.5 / 39.9 | 94 / 126 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.83 | 497.0 | 165.7 | 23.0 / 28.0 | 185.6 / 298.3 | 8.8 / 9.6 | 25.0 / 49.7 | 187 / 225 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.45 | 440.0 | 146.7 | 15.3 / 22.9 | 141.6 / 238.4 | 5.5 / 5.8 | 18.8 / 39.8 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.06 | 474.2 | 158.1 | 18.1 / 23.8 | 151.4 / 247.1 | 6.2 / 6.7 | 19.8 / 39.8 | 100 / 133 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.71 | 509.4 | 169.8 | 23.0 / 30.1 | 158.5 / 237.3 | 7.9 / 8.5 | 20.8 / 39.8 | 190 / 232 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 19.77 | 121.4 | 40.5 | 22.9 / 27.7 | 53.6 / 234.1 | 14.8 / 16.0 | 5.7 / 61.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.43 | 130.2 | 43.4 | 27.2 / 30.7 | 57.3 / 218.1 | 15.9 / 17.1 | 6.9 / 61.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.50 | 137.2 | 45.7 | 34.3 / 41.1 | 62.4 / 236.2 | 18.5 / 19.7 | 6.5 / 93.8 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 25.40 | 94.5 | 31.5 | 22.8 / 27.4 | 81.3 / 408.7 | 14.3 / 15.3 | 12.8 / 109.5 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 23.44 | 102.4 | 34.1 | 26.5 / 31.1 | 91.7 / 298.5 | 15.9 / 17.0 | 14.6 / 109.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 21.05 | 114.0 | 38.0 | 33.7 / 41.3 | 107.9 / 404.1 | 19.5 / 20.9 | 15.6 / 109.8 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.89 | 490.9 | 163.6 | 16.3 / 20.1 | 124.8 / 221.2 | 6.7 / 7.4 | 16.6 / 25.0 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.00 | 600.6 | 200.2 | 20.2 / 24.5 | 153.5 / 259.7 | 8.7 / 9.9 | 21.1 / 43.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 3.29 | 730.1 | 243.4 | 24.4 / 29.7 | 178.6 / 219.8 | 11.3 / 12.5 | 22.9 / 40.0 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 12.00 | 200.1 | 66.7 | 13.5 / 15.7 | 146.8 / 272.0 | 6.3 / 7.3 | 25.3 / 66.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 10.99 | 218.3 | 72.8 | 16.1 / 19.1 | 150.7 / 298.6 | 7.0 / 8.0 | 25.9 / 55.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 10.83 | 221.7 | 73.9 | 22.5 / 26.5 | 144.0 / 330.4 | 9.2 / 10.2 | 25.8 / 98.1 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
