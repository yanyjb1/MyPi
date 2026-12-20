# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-20 (0f273dd).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux aarch64 | Linux i686 | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 71.75 ms | 32.07 ms | 31.11 ms | 1037.55 ms | 478.58 ms | 143.91 ms | 282.94 ms |
| Warm start (attaching to running server) | 8.62 ms | 7.61 ms | 9.00 ms | 106.14 ms | 87.34 ms | 36.27 ms | 59.60 ms |
| Total wall time (requests) | 33.5s (3850 req) | 20.8s (3850 req) | 50.9s (3850 req) | 386.3s (3850 req) | 398.0s (3850 req) | 48.5s (3850 req) | 91.0s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 13.46 ms / 0.13% | 7.38 ms / 0.07% | 21.99 ms / 0.22% | 28.71 ms / 0.29% | 30.39 ms / 0.30% | 12.93 ms / 0.13% | 31.86 ms / 0.32% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.23 ms / 3.50% | 3.85 ms / 1.89% | 11.16 ms / 1245839949506.63% | 13.52 ms / 5.02% | 14.47 ms / 5.10% | 7.25 ms / 2.99% | 15.77 ms / 7.60% |
| Server burst CPU (avg / peak) | 161.6% / 234.6% | 146.2% / 209.7% | 170.9% / 259.4% | 28.6% / 215.9% | 29.3% / 216.8% | 105.8% / 170.3% | 137.3% / 234.0% |
| Per-process TUI burst CPU (avg / peak) | 29.5% / 60.0% | 27.9% / 60.0% | 28.7% / 64.9% | 3.8% / 46.9% | 4.1% / 46.4% | 21.0% / 38.1% | 22.2% / 66.7% |
| Server RSS (avg / peak) | 38.8 / 69.9 MB | 39.4 / 72.5 MB | 25.5 / 55.9 MB | 29.1 / 40.2 MB | 28.2 / 42.9 MB | 23.8 / 29.3 MB | 29.8 / 44.6 MB |
| Per-process TUI RSS (avg / peak) | 10.3 / 14.8 MB | 9.3 / 13.1 MB | 6.3 / 13.6 MB | 13.1 / 17.9 MB | 13.3 / 17.8 MB | 8.3 / 13.8 MB | 7.4 / 23.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 8.28 ~ 17.62 ms | 4.52 ~ 10.96 ms | 11.19 ~ 30.75 ms | 70.47 ~ 136.02 ms | 73.34 ~ 125.99 ms | 17.40 ~ 28.76 ms | 23.74 ~ 55.97 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.60 ms | 0.31 ms | 1.02 ms | 0.68 ms | 0.77 ms | 0.78 ms | 1.88 ms |
| Isolated scroll p99 (real terminal writes) | 2.17 ms | 1.41 ms | 3.39 ms | 2.74 ms | 3.04 ms | 1.96 ms | 4.45 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.94 / 7.68 / 17.67 ms | 0.71 / 4.08 / 7.62 ms | 3.20 / 9.25 / 18.00 ms | 7.54 / 56.14 / 490.77 ms | 8.09 / 66.83 / 462.38 ms | 1.14 / 23.94 / 245.19 ms | 2.90 / 135.26 / 256.23 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.97 / 1.54 / 3.11 | 0.88 / 1.12 | 1.68 / 1.89 / 2.07 | 12388 |
| 250 | 4 | 14.00 / 16.68 / 16.68 | 0 | 0.73 / 1.23 / 2.54 | 0.70 / 1.07 | 0.88 / 1.40 / 1.75 | 5771 |
| 500 | 3 | 17.62 / 17.62 / 17.62 | 0 | 0.66 / 1.27 / 2.03 | 0.64 / 1.07 | 0.87 / 1.05 / 1.67 | 5648 |
| 1000 | 2 | 9.44 / 9.44 / 9.44 | 0 | 0.64 / 0.99 / 1.75 | 0.62 / 0.95 | 0.74 / 0.96 / 1.11 | 9266 |
| 2000 | 1 | 8.28 / 8.28 / 8.28 | 0 | 0.60 / 2.17 / 2.90 | 0.58 / 2.10 | 0.93 / 2.16 / 2.23 | 5215 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.43 / 0.86 / 2.56 | 0.40 / 0.55 | 0.92 / 1.79 / 1.87 | 12037 |
| 250 | 4 | 10.96 / 11.40 / 11.40 | 0 | 0.35 / 0.75 / 1.67 | 0.34 / 0.54 | 0.51 / 0.76 / 0.95 | 5211 |
| 500 | 3 | 10.29 / 10.29 / 10.29 | 0 | 0.37 / 0.64 / 1.86 | 0.36 / 0.56 | 0.47 / 0.75 / 0.83 | 5866 |
| 1000 | 2 | 6.39 / 6.39 / 6.39 | 0 | 0.36 / 0.49 / 1.15 | 0.36 / 0.42 | 0.57 / 0.60 / 0.96 | 13220 |
| 2000 | 1 | 4.52 / 4.52 / 4.52 | 0 | 0.31 / 1.41 / 1.80 | 0.30 / 1.40 | 0.38 / 1.24 / 1.29 | 5302 |

</details>

<details>
<summary>Linux i686 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.45 / 2.15 / 6.57 | 6872984513064993.00 / 16017591110318686.00 | 4.47 / 6.64 / 8.44 | 13801 |
| 250 | 4 | 23.63 / 30.87 / 30.87 | 0 | 1.19 / 2.12 / 2.73 | 6788608540505276.00 / 15854603904663684.00 | 1.52 / 2.36 / 2.49 | 4924 |
| 500 | 3 | 30.75 / 30.75 / 30.75 | 0 | 1.13 / 2.08 / 3.39 | 6567323579078148.00 / 16091302094966882.00 | 1.43 / 2.60 / 3.14 | 4991 |
| 1000 | 2 | 15.47 / 15.47 / 15.47 | 0 | 1.30 / 1.81 / 3.16 | 6784313573209276.00 / 16337309850222460.00 | 3.46 / 4.28 / 4.82 | 13581 |
| 2000 | 1 | 11.19 / 11.19 / 11.19 | 0 | 1.02 / 3.39 / 3.67 | 6816934159060042.00 / 15588094380718686.00 | 1.21 / 2.55 / 3.06 | 4959 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.13 / 4.20 / 89.92 | 0.00 / 15.62 | 2.79 / 4.91 / 27.70 | 9577 |
| 250 | 4 | 136.02 / 141.59 / 141.59 | 0 | 0.96 / 1.73 / 70.74 | 0.00 / 15.62 | 1.20 / 1.72 / 1.93 | 6320 |
| 500 | 3 | 107.66 / 107.66 / 107.66 | 0 | 0.97 / 1.76 / 83.49 | 0.00 / 15.62 | 1.16 / 1.76 / 1.93 | 5623 |
| 1000 | 2 | 86.28 / 86.28 / 86.28 | 0 | 1.03 / 1.47 / 71.44 | 0.00 / 15.62 | 3.17 / 4.68 / 4.75 | 13706 |
| 2000 | 1 | 70.47 / 70.47 / 70.47 | 0 | 0.68 / 2.74 / 64.42 | 0.00 / 15.62 | 0.79 / 2.58 / 2.59 | 5096 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.05 / 1.94 / 67.33 | 0.00 / 15.62 | 1.69 / 2.09 / 2.42 | 9063 |
| 250 | 4 | 125.99 / 132.93 / 132.93 | 0 | 1.05 / 1.96 / 74.64 | 0.00 / 15.62 | 1.24 / 1.69 / 1.83 | 5587 |
| 500 | 3 | 114.67 / 114.67 / 114.67 | 0 | 0.99 / 2.06 / 73.54 | 0.00 / 15.62 | 1.42 / 2.02 / 2.06 | 5237 |
| 1000 | 2 | 91.26 / 91.26 / 91.26 | 0 | 1.12 / 1.48 / 72.47 | 0.00 / 15.62 | 1.95 / 2.31 / 2.95 | 13722 |
| 2000 | 1 | 73.34 / 73.34 / 73.34 | 0 | 0.77 / 3.04 / 66.59 | 0.00 / 15.62 | 0.73 / 1.92 / 3.29 | 5296 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.75 / 1.50 / 7.90 | 0.59 / 1.29 | 0.92 / 1.64 / 2.18 | 10981 |
| 250 | 4 | 28.76 / 29.71 / 29.71 | 0 | 0.65 / 4.22 / 19.31 | 0.51 / 1.39 | 1.55 / 7.18 / 8.49 | 5847 |
| 500 | 3 | 27.68 / 27.68 / 27.68 | 0 | 0.65 / 5.29 / 10.91 | 0.56 / 1.65 | 3.72 / 7.22 / 8.17 | 5544 |
| 1000 | 2 | 22.44 / 22.44 / 22.44 | 0 | 1.63 / 10.70 / 13.34 | 1.25 / 2.60 | 8.03 / 14.20 / 16.44 | 12810 |
| 2000 | 1 | 17.40 / 17.40 / 17.40 | 0 | 0.78 / 1.96 / 7.95 | 0.71 / 1.87 | 0.10 / 0.10 / 0.11 | 5249 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.71 / 25.55 / 137.60 | 1.82 / 2.59 | 2.94 / 5.09 / 126.79 | 11474 |
| 250 | 4 | 43.83 / 55.33 / 55.33 | 0 | 1.99 / 28.59 / 193.92 | 1.46 / 2.67 | 2.76 / 50.74 / 79.35 | 6202 |
| 500 | 3 | 55.97 / 55.97 / 55.97 | 0 | 1.99 / 14.79 / 126.65 | 1.47 / 2.55 | 8.12 / 16.76 / 84.40 | 6082 |
| 1000 | 2 | 39.00 / 39.00 / 39.00 | 0 | 3.15 / 9.47 / 29.74 | 2.10 / 2.86 | 2.80 / 8.19 / 8.64 | 13555 |
| 2000 | 1 | 23.74 / 23.74 / 23.74 | 0 | 1.88 / 4.45 / 13.45 | 1.36 / 3.64 | 2.33 / 5.04 / 5.80 | 5316 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
