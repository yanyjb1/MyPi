# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-29 (9a67ca8).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.64 ms | 30.54 ms | 35.19 ms | 76.90 ms | 131.77 ms | 586.88 ms | 489.42 ms | 65.13 ms | 129.21 ms |
| Warm start (attaching to running server) | 8.13 ms | 8.64 ms | 9.33 ms | 8.58 ms | 8.25 ms | 85.36 ms | 91.15 ms | 30.50 ms | 71.25 ms |
| Total wall time (requests) | 24.8s (3850 req) | 44.5s (3850 req) | 30.4s (3850 req) | 39.7s (3850 req) | 51.0s (3850 req) | 411.7s (3850 req) | 375.3s (3850 req) | 39.9s (3850 req) | 124.2s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 9.59 ms / 0.10% | 18.39 ms / 0.18% | 11.30 ms / 0.11% | 16.01 ms / 0.16% | 20.57 ms / 0.21% | 27.71 ms / 0.28% | 26.62 ms / 0.27% | 8.70 ms / 0.09% | 38.09 ms / 0.38% |
| TUI CPU cost (ms/req / steady-60fps core share) | 5.34 ms / 2.73% | 8.72 ms / 4.31% | 5.66 ms / 2.86% | 7.84 ms / 3.97% | 12.33 ms / 7.72% | 13.03 ms / 4.62% | 13.07 ms / 4.48% | 4.80 ms / 2.32% | 19.58 ms / 9.97% |
| Server burst CPU (avg / peak) | 157.5% / 224.7% | 164.2% / 254.5% | 149.8% / 219.6% | 161.0% / 244.4% | 160.0% / 249.8% | 25.7% / 228.8% | 27.3% / 222.6% | 87.9% / 145.4% | 119.2% / 236.4% |
| Per-process TUI burst CPU (avg / peak) | 30.1% / 60.0% | 23.7% / 55.0% | 27.1% / 50.0% | 23.7% / 55.0% | 30.5% / 65.0% | 3.5% / 46.9% | 3.8% / 54.9% | 15.8% / 29.1% | 19.3% / 51.8% |
| Server RSS (avg / peak) | 42.6 / 75.7 MB | 27.0 / 59.3 MB | 38.9 / 70.0 MB | 25.4 / 56.7 MB | 26.5 / 61.8 MB | 29.1 / 46.0 MB | 30.6 / 46.8 MB | 27.3 / 32.6 MB | 30.3 / 44.8 MB |
| Per-process TUI RSS (avg / peak) | 10.8 / 14.1 MB | 7.8 / 13.9 MB | 9.4 / 21.8 MB | 6.5 / 25.3 MB | 6.5 / 12.4 MB | 13.2 / 18.4 MB | 13.4 / 17.7 MB | 7.9 / 12.5 MB | 8.2 / 26.1 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.09% |
| Session resume first-frame p80 (250~2000 turns) | 5.58 ~ 16.48 ms | 9.63 ~ 21.58 ms | 6.58 ~ 14.08 ms | 7.88 ~ 16.97 ms | 8.29 ~ 26.66 ms | 74.22 ~ 138.21 ms | 77.31 ~ 121.41 ms | 13.74 ~ 19.05 ms | 35.92 ~ 67.10 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.47 ms | 0.72 ms | 0.47 ms | 0.80 ms | 1.29 ms | 0.78 ms | 0.74 ms | 0.37 ms | 2.12 ms |
| Isolated scroll p99 (real terminal writes) | 1.51 ms | 2.44 ms | 2.14 ms | 2.79 ms | 3.30 ms | 2.81 ms | 2.78 ms | 1.76 ms | 32.87 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.52 / 5.28 / 8.46 ms | 2.44 / 7.05 / 11.09 ms | 1.52 / 4.78 / 10.64 ms | 1.48 / 5.32 / 11.63 ms | 3.69 / 10.46 / 18.42 ms | 6.92 / 54.29 / 416.81 ms | 5.45 / 52.86 / 270.43 ms | 1.11 / 42.59 / 260.70 ms | 4.32 / 217.49 / 303.42 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.65 / 1.01 / 1.61 | 0.61 / 0.89 | 0.69 / 0.90 / 1.41 | 9667 |
| 250 | 4 | 14.78 / 18.60 / 18.60 | 0 | 0.62 / 1.04 / 2.01 | 0.60 / 0.95 | 0.83 / 0.97 / 1.14 | 5898 |
| 500 | 3 | 16.48 / 16.48 / 16.48 | 0 | 0.58 / 0.96 / 2.14 | 0.56 / 0.92 | 0.79 / 0.98 / 1.08 | 6071 |
| 1000 | 2 | 7.37 / 7.37 / 7.37 | 0 | 0.48 / 0.79 / 1.24 | 0.47 / 0.79 | 0.56 / 0.86 / 1.00 | 13438 |
| 2000 | 1 | 5.58 / 5.58 / 5.58 | 0 | 0.47 / 1.51 / 1.79 | 0.46 / 1.50 | 0.37 / 1.11 / 1.23 | 5299 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.27 / 2.32 / 5.59 | 1.15 / 1.90 | 2.61 / 4.92 / 4.95 | 12094 |
| 250 | 4 | 21.58 / 23.90 / 23.90 | 0 | 0.97 / 2.08 / 4.20 | 0.89 / 1.85 | 1.59 / 2.20 / 2.64 | 5895 |
| 500 | 3 | 19.78 / 19.78 / 19.78 | 0 | 0.96 / 2.08 / 3.25 | 0.89 / 1.76 | 1.27 / 2.22 / 3.27 | 5813 |
| 1000 | 2 | 17.30 / 17.30 / 17.30 | 0 | 0.88 / 1.99 / 4.36 | 0.85 / 1.93 | 1.28 / 1.92 / 1.97 | 6274 |
| 2000 | 1 | 9.63 / 9.63 / 9.63 | 0 | 0.72 / 2.44 / 2.75 | 0.70 / 2.44 | 0.78 / 1.84 / 2.18 | 5064 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.69 / 1.04 / 1.98 | 0.64 / 0.84 | 0.93 / 1.82 / 2.27 | 10606 |
| 250 | 4 | 10.80 / 12.13 / 12.13 | 0 | 0.57 / 0.89 / 1.96 | 0.55 / 0.85 | 0.69 / 0.93 / 1.08 | 5800 |
| 500 | 3 | 14.08 / 14.08 / 14.08 | 0 | 0.55 / 1.05 / 1.86 | 0.54 / 0.90 | 0.63 / 0.79 / 3.74 | 5037 |
| 1000 | 2 | 6.86 / 6.86 / 6.86 | 0 | 0.57 / 0.89 / 1.60 | 0.54 / 0.84 | 0.77 / 0.80 / 0.88 | 13051 |
| 2000 | 1 | 6.58 / 6.58 / 6.58 | 0 | 0.47 / 2.14 / 2.19 | 0.45 / 2.14 | 0.71 / 1.94 / 2.34 | 5168 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.04 / 2.13 / 4.15 | 0.91 / 1.80 | 2.19 / 4.04 / 4.46 | 13187 |
| 250 | 4 | 16.97 / 18.25 / 18.25 | 0 | 0.95 / 2.20 / 3.71 | 0.84 / 1.87 | 1.24 / 1.90 / 2.64 | 6224 |
| 500 | 3 | 13.94 / 13.94 / 13.94 | 0 | 0.88 / 1.94 / 4.26 | 0.79 / 1.71 | 1.13 / 2.30 / 2.63 | 5743 |
| 1000 | 2 | 10.92 / 10.92 / 10.92 | 0 | 0.79 / 1.79 / 2.97 | 0.71 / 1.62 | 1.25 / 1.79 / 1.79 | 13618 |
| 2000 | 1 | 7.88 / 7.88 / 7.88 | 0 | 0.80 / 2.79 / 3.17 | 0.72 / 2.64 | 1.04 / 2.38 / 2.40 | 5209 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.87 / 2.57 / 4.77 | 1.80 / 2.31 | 3.49 / 6.02 / 7.00 | 13379 |
| 250 | 4 | 21.07 / 27.97 / 27.97 | 0 | 1.58 / 2.74 / 3.84 | 1.52 / 2.51 | 1.99 / 2.81 / 3.05 | 5430 |
| 500 | 3 | 26.66 / 26.66 / 26.66 | 0 | 1.56 / 2.83 / 3.64 | 1.51 / 2.70 | 2.00 / 2.66 / 3.98 | 5871 |
| 1000 | 2 | 15.45 / 15.45 / 15.45 | 0 | 1.74 / 2.48 / 3.64 | 1.71 / 2.27 | 2.59 / 3.57 / 3.77 | 13494 |
| 2000 | 1 | 8.29 / 8.29 / 8.29 | 0 | 1.29 / 3.30 / 3.56 | 1.24 / 3.30 | 1.68 / 3.70 / 4.34 | 5031 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.00 / 1.74 / 67.03 | 0.00 / 15.62 | 2.37 / 3.33 / 3.51 | 8569 |
| 250 | 4 | 128.53 / 131.94 / 131.94 | 0 | 1.06 / 2.00 / 72.08 | 0.00 / 15.62 | 1.33 / 1.99 / 2.03 | 5864 |
| 500 | 3 | 138.21 / 138.21 / 138.21 | 0 | 0.98 / 2.57 / 74.32 | 0.00 / 15.62 | 1.14 / 1.76 / 2.13 | 5740 |
| 1000 | 2 | 91.90 / 91.90 / 91.90 | 0 | 0.94 / 1.92 / 65.00 | 0.00 / 15.62 | 1.20 / 1.57 / 1.59 | 7503 |
| 2000 | 1 | 74.22 / 74.22 / 74.22 | 0 | 0.78 / 2.81 / 67.98 | 0.00 / 15.62 | 1.64 / 2.16 / 2.17 | 5804 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.95 / 1.87 / 64.43 | 0.00 / 15.62 | 1.42 / 1.58 / 1.75 | 7937 |
| 250 | 4 | 119.74 / 122.38 / 122.38 | 0 | 1.03 / 2.00 / 68.93 | 0.00 / 15.62 | 1.35 / 2.80 / 4.31 | 5558 |
| 500 | 3 | 121.41 / 121.41 / 121.41 | 0 | 1.33 / 5.11 / 141.91 | 0.00 / 15.62 | 1.33 / 4.00 / 5.09 | 5937 |
| 1000 | 2 | 106.92 / 106.92 / 106.92 | 0 | 1.01 / 1.40 / 63.95 | 0.00 / 15.62 | 2.71 / 3.58 / 3.66 | 13615 |
| 2000 | 1 | 77.31 / 77.31 / 77.31 | 0 | 0.74 / 2.78 / 62.18 | 0.00 / 15.62 | 0.86 / 1.70 / 1.87 | 5265 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.56 / 1.07 / 10.89 | 0.48 / 0.74 | 0.86 / 1.32 / 1.54 | 11177 |
| 250 | 4 | 19.05 / 19.52 / 19.52 | 0 | 0.43 / 2.27 / 10.07 | 0.38 / 0.61 | 0.60 / 1.55 / 2.17 | 5172 |
| 500 | 3 | 18.93 / 18.93 / 18.93 | 0 | 0.55 / 3.86 / 7.53 | 0.46 / 0.79 | 3.16 / 4.99 / 5.44 | 5687 |
| 1000 | 2 | 13.74 / 13.74 / 13.74 | 0 | 2.38 / 8.54 / 11.66 | 0.68 / 1.48 | 7.65 / 9.29 / 10.45 | 13121 |
| 2000 | 1 | 13.95 / 13.95 / 13.95 | 0 | 0.37 / 1.76 / 6.61 | 0.32 / 1.50 | 0.56 / 1.97 / 4.79 | 5076 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.60 / 23.03 / 130.71 | 2.32 / 5.51 | 3.69 / 29.88 / 48.49 | 10214 |
| 250 | 4 | 57.96 / 59.95 / 59.95 | 0 | 2.78 / 29.41 / 129.92 | 1.96 / 7.87 | 4.21 / 18.70 / 22.93 | 5625 |
| 500 | 3 | 67.10 / 67.10 / 67.10 | 0 | 2.31 / 31.41 / 125.96 | 1.76 / 4.14 | 17.32 / 116.19 / 259.50 | 5419 |
| 1000 | 2 | 35.92 / 35.92 / 35.92 | 0 | 3.63 / 33.58 / 87.25 | 2.48 / 6.69 | 3.17 / 24.43 / 131.55 | 13851 |
| 2000 | 1 | 37.58 / 37.58 / 37.58 | 0 | 2.12 / 32.87 / 59.62 | 1.67 / 5.60 | 2.47 / 4.90 / 8.28 | 5235 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 2.22 | 1082.8 | 360.9 | 23.3 / 29.3 | 191.6 / 249.3 | 11.8 / 12.5 | 30.8 / 39.9 | 52 / 80 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 2.17 | 1106.6 | 368.9 | 27.0 / 30.8 | 208.5 / 278.0 | 12.7 / 13.7 | 32.2 / 49.9 | 96 / 132 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 2.37 | 1011.2 | 337.1 | 33.9 / 39.5 | 204.0 / 268.8 | 15.2 / 16.6 | 29.8 / 49.6 | 187 / 231 | 131 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.44 | 284.4 | 94.8 | 16.5 / 24.3 | 113.9 / 219.4 | 8.5 / 8.8 | 15.0 / 39.9 | 52 / 76 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.83 | 411.4 | 137.1 | 19.7 / 25.4 | 158.4 / 268.9 | 9.3 / 9.8 | 21.4 / 59.7 | 99 / 133 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 6.44 | 372.7 | 124.2 | 24.7 / 30.2 | 140.1 / 278.1 | 11.1 / 11.7 | 19.3 / 59.1 | 188 / 230 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.49 | 534.5 | 178.2 | 22.4 / 27.7 | 139.3 / 178.3 | 11.6 / 12.8 | 23.5 / 39.9 | 51 / 78 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.42 | 542.8 | 180.9 | 25.8 / 31.4 | 146.7 / 189.3 | 12.9 / 14.4 | 24.3 / 39.9 | 99 / 128 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.24 | 566.4 | 188.8 | 32.5 / 40.9 | 157.1 / 218.8 | 15.3 / 17.2 | 26.7 / 39.8 | 180 / 223 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.98 | 481.8 | 160.6 | 15.5 / 22.9 | 176.5 / 266.8 | 7.4 / 7.8 | 24.5 / 39.9 | 51 / 77 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.53 | 529.8 | 176.6 | 17.9 / 23.6 | 193.0 / 259.4 | 8.3 / 8.8 | 27.1 / 39.9 | 96 / 132 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.45 | 539.1 | 179.7 | 22.6 / 26.9 | 202.4 / 279.2 | 10.0 / 10.9 | 28.6 / 49.4 | 190 / 230 | 131 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.24 | 458.1 | 152.7 | 15.4 / 22.7 | 172.4 / 288.0 | 6.1 / 6.5 | 23.3 / 49.8 | 50 / 77 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.89 | 491.1 | 163.7 | 18.0 / 23.6 | 185.0 / 308.2 | 6.9 / 7.3 | 23.8 / 39.7 | 93 / 133 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.78 | 502.1 | 167.4 | 22.3 / 28.9 | 197.4 / 324.7 | 8.3 / 9.1 | 24.7 / 39.8 | 191 / 225 | 131 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 20.53 | 116.9 | 39.0 | 22.9 / 27.0 | 98.1 / 334.8 | 15.8 / 16.8 | 8.9 / 109.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.61 | 129.0 | 43.0 | 26.5 / 30.6 | 104.7 / 353.0 | 17.0 / 18.1 | 11.0 / 109.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.64 | 136.0 | 45.3 | 33.4 / 40.4 | 114.2 / 439.6 | 19.6 / 21.3 | 12.0 / 109.3 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 21.33 | 112.5 | 37.5 | 23.0 / 27.0 | 77.7 / 294.8 | 15.4 / 16.4 | 11.8 / 109.5 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 17.44 | 137.6 | 45.9 | 27.1 / 31.7 | 98.1 / 354.0 | 16.7 / 18.0 | 13.6 / 124.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 16.49 | 145.6 | 48.5 | 34.2 / 42.3 | 108.5 / 339.0 | 20.4 / 21.9 | 15.7 / 109.7 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.24 | 566.4 | 188.8 | 16.4 / 19.5 | 99.6 / 170.2 | 7.8 / 8.7 | 12.7 / 25.5 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 2.84 | 845.8 | 281.9 | 20.1 / 25.3 | 150.7 / 192.8 | 9.6 / 10.6 | 19.8 / 29.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 2.57 | 932.1 | 310.7 | 24.5 / 30.5 | 176.0 / 217.8 | 12.0 / 13.2 | 23.7 / 31.9 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 13.72 | 174.9 | 58.3 | 13.5 / 15.7 | 145.7 / 305.3 | 7.1 / 7.8 | 24.1 / 54.1 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.91 | 126.9 | 42.3 | 16.5 / 19.4 | 131.3 / 339.6 | 8.2 / 9.1 | 21.1 / 62.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 22.25 | 107.9 | 36.0 | 22.5 / 27.1 | 120.5 / 303.2 | 10.3 / 11.0 | 19.8 / 99.5 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
