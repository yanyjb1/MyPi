# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-20 (4280149).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.67 ms | 33.02 ms | 32.70 ms | 74.07 ms | 70.48 ms | 615.77 ms | 478.11 ms | 134.34 ms | 205.57 ms |
| Warm start (attaching to running server) | 9.68 ms | 8.08 ms | 7.97 ms | 8.41 ms | 8.16 ms | 76.28 ms | 69.59 ms | 20.59 ms | 23.73 ms |
| Total wall time (requests) | 39.5s (3850 req) | 38.4s (3850 req) | 22.2s (3850 req) | 38.1s (3850 req) | 42.5s (3850 req) | 293.6s (3850 req) | 271.2s (3850 req) | 47.0s (3850 req) | 64.6s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 16.35 ms / 0.16% | 15.72 ms / 0.16% | 7.88 ms / 0.08% | 15.56 ms / 0.16% | 16.98 ms / 0.17% | 20.33 ms / 0.20% | 19.15 ms / 0.19% | 11.88 ms / 0.12% | 23.00 ms / 0.23% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.77 ms / 3.94% | 9.42 ms / 5.26% | 3.87 ms / 1.85% | 7.45 ms / 3.49% | 9.57 ms / 5.72% | 9.58 ms / 3.42% | 8.63 ms / 2.96% | 6.55 ms / 2.79% | 11.02 ms / 4.88% |
| Server burst CPU (avg / peak) | 165.2% / 234.7% | 163.3% / 250.7% | 145.6% / 209.8% | 163.4% / 244.4% | 159.1% / 253.2% | 26.6% / 203.5% | 27.1% / 163.7% | 100.5% / 157.3% | 142.6% / 268.4% |
| Per-process TUI burst CPU (avg / peak) | 26.7% / 54.9% | 30.2% / 64.9% | 23.6% / 50.0% | 23.9% / 55.0% | 29.1% / 65.0% | 3.5% / 46.9% | 3.6% / 54.9% | 18.9% / 34.0% | 23.8% / 50.5% |
| Server RSS (avg / peak) | 41.3 / 79.5 MB | 28.2 / 58.7 MB | 39.2 / 73.5 MB | 26.3 / 55.6 MB | 26.9 / 55.6 MB | 30.6 / 45.2 MB | 30.8 / 45.2 MB | 25.5 / 29.1 MB | 31.5 / 44.9 MB |
| Per-process TUI RSS (avg / peak) | 10.5 / 24.2 MB | 7.2 / 13.1 MB | 9.2 / 17.1 MB | 6.5 / 22.8 MB | 6.3 / 12.4 MB | 13.1 / 18.5 MB | 13.5 / 17.3 MB | 8.1 / 11.9 MB | 7.8 / 27.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.24% / 0.18% |
| Session resume first-frame p80 (250~2000 turns) | 7.27 ~ 19.84 ms | 7.26 ~ 16.94 ms | 5.26 ~ 13.41 ms | 8.24 ~ 21.46 ms | 8.00 ~ 22.86 ms | 59.79 ~ 91.35 ms | 56.69 ~ 88.36 ms | 20.56 ~ 26.58 ms | 16.48 ~ 51.18 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.69 ms | 0.78 ms | 0.29 ms | 0.67 ms | 0.89 ms | 0.49 ms | 1.00 ms | 0.85 ms | 1.39 ms |
| Isolated scroll p99 (real terminal writes) | 2.13 ms | 2.00 ms | 1.42 ms | 2.44 ms | 2.48 ms | 2.11 ms | 3.25 ms | 3.10 ms | 3.46 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.98 / 8.17 / 22.16 ms | 2.65 / 7.41 / 14.13 ms | 0.90 / 4.54 / 11.13 ms | 1.45 / 4.85 / 11.91 ms | 2.54 / 7.83 / 23.15 ms | 4.06 / 41.79 / 155.49 ms | 5.11 / 62.67 / 520.56 ms | 0.90 / 24.27 / 247.24 ms | 2.92 / 128.31 / 374.62 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.01 / 2.16 / 13.64 | 0.91 / 1.27 | 1.29 / 2.73 / 4.94 | 10510 |
| 250 | 4 | 19.84 / 21.05 / 21.05 | 0 | 0.79 / 1.25 / 3.59 | 0.78 / 1.18 | 1.07 / 1.36 / 1.37 | 5706 |
| 500 | 3 | 14.41 / 14.41 / 14.41 | 0 | 0.80 / 1.42 / 2.82 | 0.78 / 1.22 | 0.97 / 1.44 / 1.49 | 5712 |
| 1000 | 2 | 11.99 / 11.99 / 11.99 | 0 | 0.94 / 1.62 / 2.78 | 0.88 / 1.56 | 1.50 / 2.11 / 2.15 | 11949 |
| 2000 | 1 | 7.27 / 7.27 / 7.27 | 0 | 0.69 / 2.13 / 2.34 | 0.68 / 2.13 | 0.70 / 2.06 / 2.18 | 5377 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.50 / 2.02 / 3.77 | 1.43 / 1.71 | 2.27 / 4.21 / 4.26 | 12522 |
| 250 | 4 | 16.94 / 18.03 / 18.03 | 0 | 1.02 / 1.74 / 2.95 | 0.97 / 1.48 | 1.60 / 2.08 / 2.14 | 5613 |
| 500 | 3 | 16.47 / 16.47 / 16.47 | 0 | 0.97 / 1.69 / 3.02 | 0.94 / 1.55 | 1.09 / 1.54 / 1.85 | 5773 |
| 1000 | 2 | 11.56 / 11.56 / 11.56 | 0 | 1.32 / 1.63 / 2.29 | 1.30 / 1.55 | 2.34 / 2.97 / 3.04 | 13666 |
| 2000 | 1 | 7.26 / 7.26 / 7.26 | 0 | 0.78 / 2.00 / 2.23 | 0.77 / 2.01 | 1.22 / 2.36 / 2.37 | 5122 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.40 / 0.62 / 1.37 | 0.38 / 0.50 | 0.71 / 1.51 / 1.64 | 8539 |
| 250 | 4 | 10.61 / 10.63 / 10.63 | 0 | 0.38 / 0.66 / 2.10 | 0.36 / 0.54 | 0.58 / 0.72 / 1.24 | 6362 |
| 500 | 3 | 13.41 / 13.41 / 13.41 | 0 | 0.36 / 0.67 / 1.04 | 0.35 / 0.55 | 0.52 / 0.65 / 0.70 | 5342 |
| 1000 | 2 | 7.81 / 7.81 / 7.81 | 0 | 0.41 / 0.53 / 0.87 | 0.40 / 0.48 | 0.85 / 1.02 / 1.04 | 12164 |
| 2000 | 1 | 5.26 / 5.26 / 5.26 | 0 | 0.29 / 1.42 / 1.85 | 0.29 / 1.39 | 0.44 / 1.36 / 1.40 | 5324 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.86 / 1.71 / 4.40 | 0.77 / 1.43 | 1.90 / 4.20 / 4.37 | 9902 |
| 250 | 4 | 21.46 / 25.09 / 25.09 | 0 | 0.74 / 1.60 / 2.94 | 0.66 / 1.31 | 1.24 / 2.17 / 2.35 | 5856 |
| 500 | 3 | 14.46 / 14.46 / 14.46 | 0 | 0.74 / 1.55 / 2.96 | 0.67 / 1.37 | 1.56 / 2.25 / 2.33 | 6005 |
| 1000 | 2 | 10.69 / 10.69 / 10.69 | 0 | 0.86 / 1.46 / 2.15 | 0.77 / 1.22 | 2.83 / 3.62 / 4.15 | 13382 |
| 2000 | 1 | 8.24 / 8.24 / 8.24 | 0 | 0.67 / 2.44 / 2.53 | 0.59 / 2.44 | 1.62 / 2.53 / 2.55 | 5200 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.56 / 2.00 / 3.91 | 1.50 / 1.80 | 2.71 / 5.98 / 6.55 | 12050 |
| 250 | 4 | 22.86 / 23.15 / 23.15 | 0 | 1.12 / 1.75 / 3.30 | 1.07 / 1.59 | 1.48 / 1.94 / 3.32 | 6278 |
| 500 | 3 | 14.63 / 14.63 / 14.63 | 0 | 1.07 / 1.84 / 2.65 | 1.02 / 1.68 | 1.48 / 1.88 / 2.15 | 5610 |
| 1000 | 2 | 12.05 / 12.05 / 12.05 | 0 | 1.48 / 2.04 / 3.21 | 1.44 / 1.91 | 2.13 / 3.02 / 3.44 | 13332 |
| 2000 | 1 | 8.00 / 8.00 / 8.00 | 0 | 0.89 / 2.48 / 2.69 | 0.84 / 2.40 | 1.61 / 2.60 / 2.64 | 5216 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.70 / 1.18 / 55.18 | 0.00 / 15.62 | 1.00 / 1.35 / 1.46 | 8700 |
| 250 | 4 | 91.35 / 95.88 / 95.88 | 0 | 0.69 / 1.21 / 57.58 | 0.00 / 15.62 | 0.93 / 1.31 / 1.55 | 5758 |
| 500 | 3 | 86.21 / 86.21 / 86.21 | 0 | 0.69 / 1.43 / 56.15 | 0.00 / 15.62 | 0.95 / 1.21 / 1.61 | 5788 |
| 1000 | 2 | 68.59 / 68.59 / 68.59 | 0 | 0.74 / 1.04 / 55.75 | 0.00 / 15.62 | 1.88 / 3.26 / 3.26 | 13446 |
| 2000 | 1 | 59.79 / 59.79 / 59.79 | 0 | 0.49 / 2.11 / 52.03 | 0.00 / 15.62 | 0.60 / 2.03 / 2.03 | 5113 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.60 / 1.57 / 53.07 | 0.00 / 15.62 | 1.27 / 1.96 / 2.50 | 9477 |
| 250 | 4 | 88.36 / 89.97 / 89.97 | 0 | 0.62 / 1.14 / 53.94 | 0.00 / 15.62 | 0.78 / 1.09 / 1.19 | 5546 |
| 500 | 3 | 75.51 / 75.51 / 75.51 | 0 | 0.60 / 1.16 / 49.96 | 0.00 / 15.62 | 0.81 / 1.19 / 1.28 | 5761 |
| 1000 | 2 | 64.40 / 64.40 / 64.40 | 0 | 0.64 / 0.90 / 53.45 | 0.00 / 15.62 | 1.36 / 1.62 / 1.80 | 12676 |
| 2000 | 1 | 56.69 / 56.69 / 56.69 | 0 | 1.00 / 3.25 / 63.69 | 0.00 / 15.62 | 1.46 / 2.93 / 3.02 | 5415 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.60 / 1.42 / 7.97 | 0.51 / 1.26 | 0.78 / 2.11 / 2.43 | 9299 |
| 250 | 4 | 25.32 / 26.39 / 26.39 | 0 | 0.58 / 3.68 / 15.24 | 0.50 / 1.56 | 0.81 / 3.67 / 4.23 | 5604 |
| 500 | 3 | 24.92 / 24.92 / 24.92 | 0 | 0.70 / 5.97 / 15.63 | 0.55 / 1.39 | 2.70 / 7.59 / 9.86 | 5759 |
| 1000 | 2 | 26.58 / 26.58 / 26.58 | 0 | 2.11 / 12.80 / 22.25 | 1.01 / 2.42 | 10.17 / 22.04 / 29.03 | 12967 |
| 2000 | 1 | 20.56 / 20.56 / 20.56 | 0 | 0.85 / 3.10 / 6.53 | 0.66 / 2.35 | 0.70 / 1.07 / 1.18 | 6310 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.79 / 3.52 / 13.46 | 1.23 / 1.92 | 1.50 / 3.03 / 3.28 | 10255 |
| 250 | 4 | 39.72 / 40.54 / 40.54 | 0 | 1.23 / 5.39 / 16.67 | 0.85 / 1.67 | 1.93 / 7.12 / 7.60 | 5293 |
| 500 | 3 | 51.18 / 51.18 / 51.18 | 0 | 1.37 / 5.24 / 15.36 | 0.87 / 1.54 | 2.09 / 6.30 / 10.40 | 4947 |
| 1000 | 2 | 19.68 / 19.68 / 19.68 | 0 | 2.47 / 6.70 / 13.37 | 1.43 / 1.78 | 1.77 / 5.99 / 7.27 | 13732 |
| 2000 | 1 | 16.48 / 16.48 / 16.48 | 0 | 1.39 / 3.46 / 10.50 | 1.07 / 2.43 | 1.48 / 2.61 / 2.63 | 5367 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
