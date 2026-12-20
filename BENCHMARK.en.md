# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-20 (380991b).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux aarch64 | Linux i686 | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 32.18 ms | 35.49 ms | 30.02 ms | 640.57 ms | 515.62 ms | 135.53 ms | 118.15 ms |
| Warm start (attaching to running server) | 10.04 ms | 9.74 ms | 8.26 ms | 78.07 ms | 97.19 ms | 41.35 ms | 43.27 ms |
| Total wall time (requests) | 44.3s (3850 req) | 30.2s (3850 req) | 42.1s (3850 req) | 301.4s (3850 req) | 403.9s (3850 req) | 59.0s (3850 req) | 63.0s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 16.50 ms / 0.17% | 11.43 ms / 0.11% | 17.01 ms / 0.17% | 20.95 ms / 0.21% | 30.17 ms / 0.30% | 14.15 ms / 0.14% | 22.60 ms / 0.23% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.69 ms / 3.90% | 5.80 ms / 2.78% | 8.73 ms / 9714349974893.19% | 9.96 ms / 3.41% | 14.31 ms / 4.62% | 7.54 ms / 3.19% | 11.47 ms / 5.49% |
| Server burst CPU (avg / peak) | 148.0% / 239.6% | 152.5% / 209.8% | 160.8% / 249.6% | 26.7% / 210.6% | 28.7% / 208.7% | 96.3% / 161.8% | 141.7% / 257.9% |
| Per-process TUI burst CPU (avg / peak) | 20.8% / 49.9% | 27.5% / 50.0% | 27.1% / 64.9% | 3.6% / 44.7% | 4.1% / 54.8% | 17.8% / 33.0% | 23.3% / 52.2% |
| Server RSS (avg / peak) | 42.6 / 73.6 MB | 38.3 / 74.3 MB | 25.6 / 57.7 MB | 30.5 / 47.7 MB | 28.2 / 41.9 MB | 23.8 / 29.0 MB | 31.7 / 46.1 MB |
| Per-process TUI RSS (avg / peak) | 10.4 / 22.9 MB | 9.2 / 20.0 MB | 6.3 / 16.9 MB | 13.1 / 18.4 MB | 13.2 / 17.6 MB | 8.0 / 11.4 MB | 7.3 / 25.5 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 1.25% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.12% / 0.00% | 0.00% / 0.09% |
| Session resume first-frame p80 (250~2000 turns) | 7.43 ~ 21.45 ms | 6.70 ~ 15.21 ms | 9.46 ~ 18.70 ms | 61.05 ~ 96.59 ms | 75.01 ~ 150.81 ms | 17.62 ~ 38.18 ms | 16.16 ~ 40.56 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.66 ms | 0.44 ms | 0.83 ms | 0.51 ms | 0.78 ms | 0.85 ms | 1.72 ms |
| Isolated scroll p99 (real terminal writes) | 2.16 ms | 2.04 ms | 2.64 ms | 2.27 ms | 3.10 ms | 3.34 ms | 3.22 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.95 / 9.42 / 20.21 ms | 1.60 / 5.49 / 9.79 ms | 2.48 / 7.72 / 18.81 ms | 4.46 / 42.54 / 262.36 ms | 4.62 / 55.34 / 391.80 ms | 1.46 / 49.70 / 156.40 ms | 2.84 / 127.04 / 262.43 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.99 / 1.77 / 2.93 | 0.91 / 1.24 | 1.25 / 1.89 / 1.92 | 11587 |
| 250 | 4 | 16.55 / 23.77 / 23.77 | 0 | 0.84 / 1.98 / 2.80 | 0.79 / 1.21 | 1.19 / 2.50 / 3.57 | 6180 |
| 500 | 3 | 21.45 / 21.45 / 21.45 | 0 | 0.81 / 1.29 / 2.31 | 0.80 / 1.17 | 1.10 / 1.79 / 2.49 | 5659 |
| 1000 | 2 | 14.27 / 14.27 / 14.27 | 0 | 0.90 / 1.67 / 2.62 | 0.86 / 1.31 | 1.39 / 1.49 / 1.56 | 11888 |
| 2000 | 1 | 7.43 / 7.43 / 7.43 | 0 | 0.66 / 2.16 / 2.75 | 0.65 / 2.12 | 0.79 / 1.95 / 1.97 | 5407 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.64 / 1.26 / 2.37 | 0.58 / 0.82 | 1.65 / 1.95 / 2.19 | 10093 |
| 250 | 4 | 15.21 / 15.36 / 15.36 | 0 | 0.57 / 0.83 / 1.95 | 0.54 / 0.78 | 0.82 / 1.03 / 1.06 | 6266 |
| 500 | 3 | 13.86 / 13.86 / 13.86 | 0 | 0.54 / 0.86 / 2.07 | 0.52 / 0.78 | 0.62 / 0.77 / 0.82 | 5524 |
| 1000 | 2 | 7.29 / 7.29 / 7.29 | 0 | 0.53 / 0.80 / 1.08 | 0.52 / 0.76 | 0.80 / 0.92 / 0.93 | 12409 |
| 2000 | 1 | 6.70 / 6.70 / 6.70 | 0 | 0.44 / 2.04 / 2.12 | 0.42 / 2.04 | 0.59 / 1.96 / 1.97 | 5327 |

</details>

<details>
<summary>Linux i686 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.19 / 1.81 / 3.88 | 6736853153796325.00 / 15759714951674986.00 | 2.19 / 4.41 / 4.67 | 13704 |
| 250 | 4 | 18.68 / 21.43 / 21.43 | 0 | 0.95 / 1.60 / 3.50 | 7017209102547812.00 / 16122880068916610.00 | 1.34 / 1.81 / 2.08 | 6415 |
| 500 | 3 | 18.70 / 18.70 / 18.70 | 0 | 0.97 / 1.75 / 2.66 | 6583676615518061.00 / 15850271279094432.00 | 1.02 / 1.38 / 2.53 | 5849 |
| 1000 | 2 | 13.13 / 13.13 / 13.13 | 0 | 0.95 / 1.42 / 3.37 | 6240441246041506.00 / 15265631534669890.00 | 2.00 / 3.62 / 4.06 | 13573 |
| 2000 | 1 | 9.46 / 9.46 / 9.46 | 0 | 0.83 / 2.64 / 2.82 | 6647560989870916.00 / 15885473793125122.00 | 0.66 / 2.13 / 2.25 | 5304 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.75 / 1.40 / 54.13 | 0.00 / 15.62 | 1.08 / 1.80 / 1.90 | 8193 |
| 250 | 4 | 96.59 / 97.12 / 97.12 | 0 | 0.71 / 1.21 / 58.53 | 0.00 / 15.62 | 0.96 / 1.46 / 1.75 | 5919 |
| 500 | 3 | 86.09 / 86.09 / 86.09 | 0 | 0.67 / 1.37 / 56.73 | 0.00 / 15.62 | 0.99 / 1.26 / 1.65 | 5631 |
| 1000 | 2 | 74.58 / 74.58 / 74.58 | 0 | 0.79 / 1.03 / 59.05 | 0.00 / 15.62 | 1.72 / 2.20 / 2.31 | 13813 |
| 2000 | 1 | 61.05 / 61.05 / 61.05 | 0 | 0.51 / 2.27 / 55.67 | 0.00 / 15.62 | 0.77 / 1.57 / 1.59 | 6126 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.05 / 1.79 / 74.55 | 0.00 / 15.62 | 1.98 / 3.85 / 3.94 | 8613 |
| 250 | 4 | 150.81 / 155.31 / 155.31 | 0 | 1.00 / 1.63 / 75.55 | 0.00 / 15.62 | 1.43 / 1.86 / 2.05 | 5201 |
| 500 | 3 | 120.26 / 120.26 / 120.26 | 0 | 0.97 / 1.69 / 74.07 | 0.00 / 15.62 | 1.22 / 1.69 / 1.92 | 5297 |
| 1000 | 2 | 97.42 / 97.42 / 97.42 | 0 | 0.82 / 1.45 / 66.24 | 0.00 / 15.62 | 1.28 / 1.67 / 1.96 | 13687 |
| 2000 | 1 | 75.01 / 75.01 / 75.01 | 0 | 0.78 / 3.10 / 69.69 | 0.00 / 15.62 | 1.03 / 2.09 / 3.37 | 5753 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.86 / 2.38 / 17.66 | 0.70 / 1.61 | 1.89 / 4.49 / 5.40 | 10638 |
| 250 | 4 | 38.18 / 39.05 / 39.05 | 0 | 0.74 / 4.47 / 16.49 | 0.59 / 1.72 | 1.18 / 8.17 / 13.64 | 6300 |
| 500 | 3 | 25.39 / 25.39 / 25.39 | 0 | 0.74 / 5.36 / 13.70 | 0.64 / 1.56 | 2.93 / 9.93 / 14.93 | 5251 |
| 1000 | 2 | 17.62 / 17.62 / 17.62 | 0 | 1.34 / 12.23 / 21.20 | 0.93 / 2.65 | 9.16 / 13.61 / 16.75 | 12329 |
| 2000 | 1 | 18.52 / 18.52 / 18.52 | 0 | 0.85 / 3.34 / 15.15 | 0.74 / 3.21 | 0.90 / 2.43 / 3.31 | 4637 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.06 / 9.68 / 25.05 | 1.30 / 5.13 | 1.81 / 3.85 / 4.50 | 11677 |
| 250 | 4 | 35.65 / 38.19 / 38.19 | 0 | 1.22 / 3.07 / 18.54 | 0.88 / 1.40 | 1.87 / 3.45 / 6.04 | 5410 |
| 500 | 3 | 40.56 / 40.56 / 40.56 | 0 | 1.34 / 5.65 / 14.42 | 0.92 / 1.50 | 2.36 / 10.99 / 17.56 | 5199 |
| 1000 | 2 | 25.67 / 25.67 / 25.67 | 0 | 2.34 / 9.08 / 18.84 | 1.51 / 5.84 | 2.46 / 8.07 / 10.22 | 13421 |
| 2000 | 1 | 16.16 / 16.16 / 16.16 | 0 | 1.72 / 3.22 / 8.96 | 1.13 / 2.12 | 1.81 / 2.40 / 2.53 | 5480 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
