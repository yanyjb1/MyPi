# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-26 (62e4fd3).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.3 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 61.17 ms | 31.40 ms | 76.61 ms | 123.76 ms | 31.95 ms | 652.74 ms | 754.15 ms | 121.68 ms | 225.00 ms |
| Warm start (attaching to running server) | 9.66 ms | 7.84 ms | 9.64 ms | 8.89 ms | 7.54 ms | 80.06 ms | 115.33 ms | 37.95 ms | 29.90 ms |
| Total wall time (requests) | 34.9s (3850 req) | 37.8s (3850 req) | 30.9s (3850 req) | 42.3s (3850 req) | 37.6s (3850 req) | 305.7s (3850 req) | 388.2s (3850 req) | 47.2s (3850 req) | 88.6s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 13.80 ms / 0.14% | 15.15 ms / 0.15% | 11.57 ms / 0.12% | 17.02 ms / 0.17% | 15.78 ms / 0.16% | 21.19 ms / 0.21% | 30.47 ms / 0.30% | 11.25 ms / 0.11% | 28.30 ms / 0.28% |
| TUI CPU cost (ms/req / steady-60fps core share) | 6.22 ms / 3.17% | 9.20 ms / 5.49% | 5.88 ms / 2.97% | 8.16 ms / 4.03% | 8.96 ms / 5.55% | 9.58 ms / 3.05% | 14.51 ms / 4.64% | 6.29 ms / 3.09% | 14.33 ms / 7.16% |
| Server burst CPU (avg / peak) | 158.7% / 239.6% | 159.9% / 254.8% | 151.3% / 214.8% | 160.2% / 239.8% | 167.6% / 262.5% | 26.7% / 218.7% | 30.1% / 205.1% | 94.5% / 158.9% | 125.2% / 245.1% |
| Per-process TUI burst CPU (avg / peak) | 22.3% / 49.9% | 30.3% / 65.0% | 26.9% / 50.0% | 23.0% / 50.0% | 31.6% / 65.0% | 3.5% / 38.9% | 4.2% / 49.3% | 17.2% / 33.2% | 20.8% / 50.5% |
| Server RSS (avg / peak) | 40.0 / 72.9 MB | 27.5 / 59.5 MB | 39.6 / 73.3 MB | 25.9 / 57.5 MB | 25.6 / 55.1 MB | 30.5 / 45.2 MB | 27.7 / 44.3 MB | 24.4 / 28.5 MB | 30.7 / 45.3 MB |
| Per-process TUI RSS (avg / peak) | 10.5 / 23.4 MB | 7.2 / 10.2 MB | 9.2 / 23.1 MB | 6.6 / 14.0 MB | 6.4 / 9.2 MB | 13.1 / 17.9 MB | 13.2 / 17.8 MB | 7.5 / 13.6 MB | 8.0 / 25.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 6.69 ~ 21.06 ms | 7.83 ~ 16.98 ms | 6.52 ~ 14.56 ms | 8.44 ~ 21.40 ms | 6.90 ~ 19.27 ms | 58.97 ~ 92.20 ms | 81.85 ~ 136.27 ms | 17.54 ~ 48.71 ms | 29.21 ~ 54.05 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.55 ms | 0.88 ms | 0.54 ms | 0.89 ms | 1.00 ms | 0.55 ms | 0.76 ms | 0.39 ms | 2.16 ms |
| Isolated scroll p99 (real terminal writes) | 1.75 ms | 2.10 ms | 2.19 ms | 2.87 ms | 2.32 ms | 1.97 ms | 3.09 ms | 2.08 ms | 7.94 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.74 / 6.79 / 17.31 ms | 2.03 / 6.59 / 15.08 ms | 1.38 / 5.97 / 11.63 ms | 1.58 / 5.67 / 11.15 ms | 2.60 / 7.82 / 11.64 ms | 3.66 / 40.21 / 221.92 ms | 7.20 / 62.03 / 395.65 ms | 1.03 / 23.40 / 260.89 ms | 2.78 / 156.75 / 376.05 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.79 / 1.13 / 2.43 | 0.73 / 0.96 | 0.89 / 1.08 / 1.35 | 13143 |
| 250 | 4 | 14.81 / 15.59 / 15.59 | 0 | 0.67 / 1.10 / 2.14 | 0.65 / 0.99 | 0.92 / 1.65 / 1.95 | 5515 |
| 500 | 3 | 21.06 / 21.06 / 21.06 | 0 | 0.65 / 1.09 / 1.80 | 0.63 / 0.99 | 0.65 / 0.89 / 1.44 | 5701 |
| 1000 | 2 | 11.53 / 11.53 / 11.53 | 0 | 0.75 / 1.20 / 1.60 | 0.70 / 1.09 | 0.99 / 1.15 / 1.37 | 12918 |
| 2000 | 1 | 6.69 / 6.69 / 6.69 | 0 | 0.55 / 1.75 / 2.29 | 0.53 / 1.73 | 0.69 / 1.80 / 1.84 | 5329 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.51 / 2.29 / 3.98 | 1.46 / 2.05 | 2.07 / 3.61 / 3.73 | 12394 |
| 250 | 4 | 16.98 / 18.93 / 18.93 | 0 | 1.25 / 2.22 / 3.33 | 1.21 / 2.07 | 1.45 / 1.96 / 2.03 | 8873 |
| 500 | 3 | 13.94 / 13.94 / 13.94 | 0 | 1.04 / 1.79 / 2.96 | 1.02 / 1.71 | 1.40 / 1.72 / 3.83 | 5752 |
| 1000 | 2 | 10.04 / 10.04 / 10.04 | 0 | 1.20 / 2.17 / 2.80 | 1.18 / 2.05 | 1.65 / 2.21 / 2.56 | 7117 |
| 2000 | 1 | 7.83 / 7.83 / 7.83 | 0 | 0.88 / 2.10 / 3.51 | 0.85 / 2.07 | 1.28 / 2.40 / 3.47 | 5211 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.66 / 1.17 / 2.23 | 0.61 / 0.83 | 1.11 / 1.62 / 1.91 | 12406 |
| 250 | 4 | 14.56 / 14.73 / 14.73 | 0 | 0.63 / 1.05 / 1.90 | 0.59 / 0.92 | 0.71 / 1.16 / 1.43 | 6474 |
| 500 | 3 | 12.34 / 12.34 / 12.34 | 0 | 0.59 / 1.02 / 2.38 | 0.56 / 0.93 | 0.75 / 1.06 / 1.15 | 5773 |
| 1000 | 2 | 8.83 / 8.83 / 8.83 | 0 | 0.65 / 0.91 / 2.42 | 0.62 / 0.80 | 1.49 / 1.89 / 1.89 | 13083 |
| 2000 | 1 | 6.52 / 6.52 / 6.52 | 0 | 0.54 / 2.19 / 2.59 | 0.46 / 2.13 | 0.56 / 2.07 / 2.07 | 5254 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.01 / 2.28 / 5.17 | 0.88 / 1.91 | 2.14 / 2.90 / 2.99 | 11501 |
| 250 | 4 | 21.40 / 21.98 / 21.98 | 0 | 0.94 / 1.94 / 3.37 | 0.84 / 1.66 | 1.24 / 1.78 / 2.31 | 6788 |
| 500 | 3 | 19.74 / 19.74 / 19.74 | 0 | 0.89 / 2.34 / 4.24 | 0.80 / 2.05 | 1.05 / 1.92 / 2.42 | 5477 |
| 1000 | 2 | 10.77 / 10.77 / 10.77 | 0 | 1.06 / 2.28 / 3.25 | 0.93 / 1.88 | 3.05 / 3.70 / 3.93 | 13026 |
| 2000 | 1 | 8.44 / 8.44 / 8.44 | 0 | 0.89 / 2.87 / 3.25 | 0.71 / 2.86 | 1.14 / 2.58 / 2.62 | 5309 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.43 / 1.99 / 4.63 | 1.39 / 1.80 | 1.41 / 2.19 / 2.92 | 12437 |
| 250 | 4 | 19.25 / 26.31 / 26.31 | 0 | 1.18 / 2.03 / 3.33 | 1.15 / 1.93 | 1.36 / 1.89 / 2.04 | 5990 |
| 500 | 3 | 19.27 / 19.27 / 19.27 | 0 | 1.11 / 1.99 / 2.79 | 1.09 / 1.90 | 1.32 / 1.68 / 1.91 | 5662 |
| 1000 | 2 | 9.66 / 9.66 / 9.66 | 0 | 1.14 / 1.81 / 3.05 | 1.13 / 1.81 | 1.37 / 1.55 / 2.20 | 7364 |
| 2000 | 1 | 6.90 / 6.90 / 6.90 | 0 | 1.00 / 2.32 / 2.69 | 0.94 / 2.32 | 1.02 / 2.20 / 2.72 | 5425 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.68 / 1.47 / 55.35 | 0.00 / 15.62 | 1.42 / 2.16 / 2.27 | 8427 |
| 250 | 4 | 92.20 / 97.02 / 97.02 | 0 | 0.76 / 1.34 / 58.67 | 0.00 / 15.62 | 0.86 / 1.14 / 1.27 | 5605 |
| 500 | 3 | 85.37 / 85.37 / 85.37 | 0 | 0.66 / 1.32 / 58.25 | 0.00 / 15.62 | 0.87 / 1.36 / 1.61 | 5113 |
| 1000 | 2 | 69.17 / 69.17 / 69.17 | 0 | 0.75 / 1.40 / 62.41 | 0.00 / 15.62 | 1.80 / 2.85 / 3.03 | 13825 |
| 2000 | 1 | 58.97 / 58.97 / 58.97 | 0 | 0.55 / 1.97 / 59.36 | 0.00 / 15.62 | 0.66 / 2.12 / 2.14 | 5411 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.10 / 4.46 / 93.43 | 0.00 / 15.62 | 1.89 / 9.18 / 10.45 | 7588 |
| 250 | 4 | 136.27 / 137.64 / 137.64 | 0 | 1.09 / 2.25 / 84.51 | 0.00 / 15.62 | 1.33 / 2.66 / 6.34 | 5761 |
| 500 | 3 | 133.06 / 133.06 / 133.06 | 0 | 1.01 / 2.42 / 89.42 | 0.00 / 15.62 | 1.47 / 2.38 / 2.50 | 5661 |
| 1000 | 2 | 106.03 / 106.03 / 106.03 | 0 | 1.05 / 1.56 / 73.41 | 0.00 / 15.62 | 2.74 / 3.89 / 6.06 | 13492 |
| 2000 | 1 | 81.85 / 81.85 / 81.85 | 0 | 0.76 / 3.09 / 69.94 | 0.00 / 15.62 | 1.02 / 3.20 / 3.23 | 5136 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.90 / 2.42 / 12.17 | 0.76 / 1.69 | 0.90 / 2.46 / 3.37 | 11224 |
| 250 | 4 | 48.71 / 115.50 / 115.50 | 0 | 0.71 / 3.55 / 18.44 | 0.58 / 1.67 | 1.52 / 8.72 / 10.31 | 5063 |
| 500 | 3 | 28.32 / 28.32 / 28.32 | 0 | 0.77 / 4.89 / 11.02 | 0.62 / 1.66 | 2.99 / 8.36 / 11.91 | 6228 |
| 1000 | 2 | 24.49 / 24.49 / 24.49 | 0 | 1.10 / 10.48 / 16.21 | 0.75 / 1.87 | 11.09 / 19.64 / 20.09 | 12508 |
| 2000 | 1 | 17.54 / 17.54 / 17.54 | 0 | 0.39 / 2.08 / 6.52 | 0.33 / 1.65 | 0.50 / 1.44 / 1.54 | 5271 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.10 / 14.07 / 51.73 | 1.82 / 2.82 | 2.37 / 15.06 / 19.92 | 12931 |
| 250 | 4 | 50.72 / 52.71 / 52.71 | 0 | 1.73 / 9.29 / 77.19 | 1.25 / 2.34 | 2.82 / 25.75 / 34.78 | 5270 |
| 500 | 3 | 54.05 / 54.05 / 54.05 | 0 | 1.86 / 16.10 / 123.33 | 1.37 / 2.56 | 8.03 / 47.63 / 125.86 | 5555 |
| 1000 | 2 | 33.19 / 33.19 / 33.19 | 0 | 2.68 / 41.41 / 128.04 | 1.77 / 2.97 | 2.63 / 52.08 / 73.31 | 14045 |
| 2000 | 1 | 29.21 / 29.21 / 29.21 | 0 | 2.16 / 7.94 / 69.00 | 1.58 / 4.85 | 3.27 / 7.08 / 20.88 | 5302 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.22 | 460.0 | 153.3 | 21.1 / 28.8 | 122.9 / 189.2 | 10.2 / 10.9 | 18.9 / 39.9 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.17 | 463.9 | 154.6 | 26.8 / 34.3 | 126.7 / 199.1 | 11.6 / 12.2 | 19.3 / 39.6 | 100 / 132 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.98 | 481.9 | 160.6 | 34.1 / 41.3 | 140.0 / 248.4 | 14.2 / 15.0 | 21.5 / 39.8 | 182 / 234 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.04 | 789.4 | 263.1 | 16.5 / 24.1 | 218.3 / 299.3 | 6.9 / 7.3 | 27.9 / 59.8 | 52 / 79 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 2.94 | 817.5 | 272.5 | 19.2 / 24.2 | 229.9 / 318.9 | 7.6 / 8.2 | 29.4 / 49.8 | 93 / 135 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.06 | 784.1 | 261.4 | 22.6 / 26.8 | 229.9 / 319.5 | 9.2 / 10.3 | 30.1 / 59.6 | 178 / 221 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.96 | 606.4 | 202.1 | 21.8 / 29.2 | 156.8 / 199.4 | 10.5 / 11.6 | 27.3 / 49.8 | 52 / 77 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.96 | 606.3 | 202.1 | 25.3 / 29.6 | 161.6 / 209.3 | 11.9 / 13.2 | 27.5 / 39.9 | 94 / 125 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.85 | 623.6 | 207.9 | 31.9 / 40.1 | 177.4 / 238.6 | 14.3 / 16.4 | 29.4 / 49.7 | 188 / 220 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.72 | 419.5 | 139.8 | 15.3 / 23.1 | 180.7 / 288.8 | 6.3 / 6.7 | 25.0 / 39.8 | 52 / 75 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.18 | 463.0 | 154.3 | 17.9 / 23.5 | 195.7 / 269.0 | 7.2 / 7.9 | 26.8 / 49.8 | 97 / 131 | 66 / 106 |
| 64 | 800 | 2400 | 800 | 0 | 5.21 | 461.0 | 153.7 | 22.4 / 26.4 | 204.9 / 278.7 | 8.9 / 9.8 | 29.0 / 59.0 | 178 / 224 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.14 | 764.8 | 254.9 | 15.4 / 22.8 | 224.3 / 309.2 | 5.5 / 5.9 | 27.9 / 49.9 | 52 / 80 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.19 | 753.5 | 251.2 | 17.5 / 23.5 | 233.4 / 339.4 | 6.2 / 6.7 | 27.6 / 49.8 | 93 / 130 | 66 / 106 |
| 64 | 800 | 2400 | 800 | 0 | 3.39 | 707.6 | 235.9 | 21.4 / 24.8 | 228.7 / 349.2 | 7.6 / 8.5 | 26.8 / 49.8 | 171 / 223 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 25.74 | 93.2 | 31.1 | 23.2 / 27.5 | 52.1 / 280.6 | 15.0 / 16.1 | 5.4 / 93.5 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 23.61 | 101.7 | 33.9 | 27.1 / 31.0 | 58.1 / 326.7 | 16.4 / 17.7 | 5.8 / 74.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 22.25 | 107.9 | 36.0 | 34.0 / 40.3 | 65.2 / 349.2 | 18.5 / 19.6 | 6.1 / 93.5 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 23.51 | 102.1 | 34.0 | 22.6 / 25.8 | 76.3 / 362.9 | 14.3 / 15.3 | 11.4 / 109.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 21.26 | 112.9 | 37.6 | 26.8 / 31.2 | 87.6 / 279.3 | 15.9 / 17.0 | 14.4 / 109.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 20.02 | 119.9 | 40.0 | 34.2 / 41.2 | 96.7 / 386.0 | 19.3 / 21.0 | 14.4 / 109.5 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.75 | 417.5 | 139.2 | 16.3 / 19.8 | 129.8 / 248.2 | 7.3 / 8.1 | 17.9 / 34.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 3.42 | 701.4 | 233.8 | 19.5 / 24.2 | 153.3 / 226.2 | 8.5 / 9.5 | 20.4 / 36.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 3.57 | 672.1 | 224.0 | 25.1 / 29.8 | 180.4 / 224.3 | 11.1 / 12.4 | 22.9 / 33.7 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 12.52 | 191.7 | 63.9 | 13.2 / 16.0 | 143.3 / 256.6 | 6.1 / 7.2 | 24.5 / 72.2 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 8.26 | 290.7 | 96.9 | 15.8 / 18.5 | 162.8 / 311.7 | 6.9 / 8.2 | 28.9 / 51.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 12.17 | 197.2 | 65.7 | 21.5 / 27.3 | 143.6 / 228.2 | 9.7 / 10.6 | 24.3 / 61.1 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
