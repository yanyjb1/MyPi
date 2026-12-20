# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-20 (d7b335b).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux aarch64 | Linux i686 | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 32.45 ms | 55.43 ms | 30.04 ms | 455.29 ms | 568.71 ms | 139.95 ms | 157.67 ms |
| Warm start (attaching to running server) | 10.59 ms | 10.09 ms | 8.04 ms | 89.56 ms | 83.59 ms | 34.07 ms | 33.51 ms |
| Total wall time (requests) | 37.0s (3850 req) | 29.0s (3850 req) | 41.6s (3850 req) | 352.0s (3850 req) | 308.5s (3850 req) | 38.9s (3850 req) | 102.1s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 14.73 ms / 0.15% | 11.15 ms / 0.11% | 16.72 ms / 0.17% | 25.03 ms / 0.25% | 23.89 ms / 0.24% | 8.56 ms / 0.09% | 35.60 ms / 0.36% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.41 ms / 3.53% | 5.52 ms / 2.70% | 9.29 ms / 5.53% | 12.32 ms / 4.05% | 11.27 ms / 3.86% | 4.68 ms / 2.25% | 16.69 ms / 6.98% |
| Server burst CPU (avg / peak) | 159.0% / 239.7% | 155.3% / 209.8% | 159.9% / 247.9% | 27.3% / 231.1% | 29.8% / 195.6% | 88.4% / 132.5% | 137.1% / 252.5% |
| Per-process TUI burst CPU (avg / peak) | 25.8% / 64.9% | 27.5% / 59.9% | 29.8% / 65.0% | 3.8% / 46.9% | 4.0% / 38.9% | 17.0% / 30.6% | 18.7% / 74.0% |
| Server RSS (avg / peak) | 43.0 / 78.2 MB | 39.0 / 71.2 MB | 27.0 / 57.9 MB | 30.2 / 44.1 MB | 28.2 / 43.7 MB | 23.1 / 28.1 MB | 32.7 / 46.8 MB |
| Per-process TUI RSS (avg / peak) | 10.4 / 19.2 MB | 9.2 / 26.3 MB | 6.3 / 8.6 MB | 13.1 / 18.0 MB | 13.4 / 18.1 MB | 8.2 / 11.3 MB | 7.1 / 25.0 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.12% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 7.25 ~ 17.70 ms | 6.76 ~ 13.90 ms | 7.73 ~ 25.00 ms | 69.49 ~ 121.88 ms | 66.63 ~ 99.93 ms | 10.39 ~ 22.98 ms | 23.46 ~ 60.44 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.59 ms | 0.45 ms | 0.88 ms | 0.56 ms | 0.57 ms | 0.38 ms | 1.63 ms |
| Isolated scroll p99 (real terminal writes) | 2.05 ms | 2.03 ms | 2.41 ms | 2.77 ms | 2.63 ms | 1.57 ms | 3.00 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 2.02 / 8.03 / 18.23 ms | 0.83 / 5.10 / 10.54 ms | 2.70 / 7.57 / 14.25 ms | 5.56 / 43.32 / 500.70 ms | 5.01 / 53.90 / 316.62 ms | 0.98 / 16.50 / 209.37 ms | 2.39 / 134.23 / 375.48 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.89 / 1.31 / 2.23 | 0.84 / 1.08 | 1.56 / 2.17 / 2.92 | 11021 |
| 250 | 4 | 16.18 / 19.95 / 19.95 | 0 | 0.74 / 1.23 / 1.92 | 0.71 / 1.01 | 0.94 / 1.56 / 5.45 | 5785 |
| 500 | 3 | 17.70 / 17.70 / 17.70 | 0 | 0.70 / 1.17 / 1.65 | 0.68 / 1.10 | 0.86 / 1.06 / 1.19 | 5805 |
| 1000 | 2 | 10.35 / 10.35 / 10.35 | 0 | 0.82 / 1.52 / 2.34 | 0.74 / 1.15 | 1.18 / 1.61 / 1.87 | 13386 |
| 2000 | 1 | 7.25 / 7.25 / 7.25 | 0 | 0.59 / 2.05 / 2.41 | 0.57 / 2.04 | 0.90 / 2.02 / 2.07 | 5187 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.63 / 0.97 / 2.11 | 0.58 / 0.76 | 1.02 / 1.50 / 2.45 | 9624 |
| 250 | 4 | 12.44 / 14.03 / 14.03 | 0 | 0.53 / 0.89 / 2.10 | 0.51 / 0.72 | 0.69 / 1.34 / 1.77 | 6073 |
| 500 | 3 | 13.90 / 13.90 / 13.90 | 0 | 0.54 / 0.89 / 1.83 | 0.52 / 0.83 | 0.64 / 0.76 / 1.15 | 5269 |
| 1000 | 2 | 11.45 / 11.45 / 11.45 | 0 | 0.51 / 0.76 / 1.47 | 0.50 / 0.62 | 0.80 / 0.95 / 0.95 | 13022 |
| 2000 | 1 | 6.76 / 6.76 / 6.76 | 0 | 0.45 / 2.03 / 2.14 | 0.43 / 2.03 | 0.55 / 1.78 / 2.01 | 5369 |

</details>

<details>
<summary>Linux i686 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.47 / 2.07 / 5.69 | 1.39 / 1.67 | 1.78 / 4.97 / 5.50 | 13121 |
| 250 | 4 | 15.10 / 20.65 / 20.65 | 0 | 1.26 / 1.96 / 2.75 | 1.20 / 1.70 | 1.97 / 3.24 / 3.35 | 7543 |
| 500 | 3 | 25.00 / 25.00 / 25.00 | 0 | 1.03 / 1.83 / 4.79 | 0.99 / 1.68 | 2.01 / 3.45 / 3.83 | 6078 |
| 1000 | 2 | 13.15 / 13.15 / 13.15 | 0 | 1.02 / 1.55 / 2.74 | 0.96 / 1.44 | 2.23 / 3.38 / 3.67 | 13780 |
| 2000 | 1 | 7.73 / 7.73 / 7.73 | 0 | 0.88 / 2.41 / 2.62 | 0.85 / 2.37 | 1.63 / 2.68 / 3.00 | 5334 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.84 / 1.81 / 69.09 | 0.00 / 15.62 | 1.30 / 1.76 / 1.97 | 7489 |
| 250 | 4 | 121.88 / 124.36 / 124.36 | 0 | 0.89 / 1.59 / 70.79 | 0.00 / 15.62 | 1.30 / 1.91 / 2.36 | 6018 |
| 500 | 3 | 107.81 / 107.81 / 107.81 | 0 | 0.87 / 1.59 / 72.72 | 0.00 / 15.62 | 1.17 / 1.56 / 2.02 | 6043 |
| 1000 | 2 | 85.15 / 85.15 / 85.15 | 0 | 0.91 / 1.37 / 69.78 | 0.00 / 15.62 | 2.04 / 2.49 / 2.55 | 13503 |
| 2000 | 1 | 69.49 / 69.49 / 69.49 | 0 | 0.56 / 2.77 / 64.88 | 0.00 / 15.62 | 0.84 / 2.03 / 3.21 | 5426 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.79 / 1.75 / 61.27 | 0.00 / 15.62 | 1.34 / 2.10 / 2.48 | 7384 |
| 250 | 4 | 99.93 / 99.94 / 99.94 | 0 | 0.79 / 1.32 / 66.24 | 0.00 / 15.62 | 1.18 / 1.77 / 2.09 | 5944 |
| 500 | 3 | 85.50 / 85.50 / 85.50 | 0 | 0.83 / 1.50 / 61.35 | 0.00 / 15.62 | 1.02 / 1.82 / 1.85 | 5463 |
| 1000 | 2 | 73.76 / 73.76 / 73.76 | 0 | 0.90 / 1.35 / 61.45 | 0.00 / 15.62 | 1.93 / 2.15 / 2.18 | 13098 |
| 2000 | 1 | 66.63 / 66.63 / 66.63 | 0 | 0.57 / 2.63 / 56.48 | 0.00 / 15.62 | 0.64 / 2.45 / 2.46 | 5030 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.56 / 1.44 / 7.52 | 0.48 / 0.76 | 0.90 / 2.03 / 2.54 | 9184 |
| 250 | 4 | 19.91 / 20.00 / 20.00 | 0 | 0.50 / 2.97 / 10.64 | 0.41 / 0.71 | 1.32 / 2.92 / 3.85 | 5846 |
| 500 | 3 | 22.98 / 22.98 / 22.98 | 0 | 0.54 / 4.47 / 8.03 | 0.45 / 0.87 | 3.61 / 4.73 / 5.81 | 5519 |
| 1000 | 2 | 10.39 / 10.39 / 10.39 | 0 | 0.58 / 4.46 / 12.03 | 0.51 / 0.94 | 0.62 / 0.95 / 3.14 | 13433 |
| 2000 | 1 | 11.92 / 11.92 / 11.92 | 0 | 0.38 / 1.57 / 5.63 | 0.33 / 1.55 | 0.44 / 1.60 / 1.64 | 5249 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.71 / 7.83 / 39.75 | 1.63 / 3.05 | 3.29 / 8.21 / 14.17 | 10273 |
| 250 | 4 | 60.44 / 64.27 / 64.27 | 0 | 1.86 / 8.42 / 41.92 | 1.35 / 2.42 | 3.40 / 14.70 / 18.55 | 6079 |
| 500 | 3 | 55.60 / 55.60 / 55.60 | 0 | 2.18 / 10.71 / 97.98 | 1.50 / 3.02 | 4.04 / 18.57 / 23.11 | 6115 |
| 1000 | 2 | 37.33 / 37.33 / 37.33 | 0 | 1.92 / 6.14 / 60.78 | 1.43 / 3.37 | 2.35 / 5.92 / 10.48 | 6310 |
| 2000 | 1 | 23.46 / 23.46 / 23.46 | 0 | 1.63 / 3.00 / 16.04 | 1.25 / 2.30 | 1.95 / 2.86 / 3.17 | 5267 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
