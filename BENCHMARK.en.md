# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-16 (46686b9).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests with tool calls, context compaction, model switching, session resume, and 9,000 randomized scroll frames.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux aarch64 | Linux i686 | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.84 ms | 76.54 ms | 31.95 ms | 562.32 ms | 576.72 ms | 87.87 ms | 162.28 ms |
| Warm start (attaching to running server) | 9.95 ms | 9.77 ms | 8.90 ms | 78.99 ms | 76.21 ms | 25.05 ms | 33.53 ms |
| Total wall time (requests) | 42.9s (3850 req) | 33.1s (3850 req) | 41.9s (3850 req) | 307.9s (3850 req) | 267.7s (3850 req) | 38.4s (3850 req) | 102.1s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 19.36 ms / 0.19% | 13.66 ms / 0.14% | 19.80 ms / 0.20% | 22.02 ms / 0.22% | 20.17 ms / 0.20% | 9.31 ms / 0.09% | 37.13 ms / 0.37% |
| TUI CPU cost (ms/req / est. 60fps scroll) | 6.76 ms / 4.12% | 4.87 ms / 2.74% | 8.70 ms / 10.99% | 11.37 ms / 11.36% | 9.32 ms / 6.64% | 4.85 ms / 5.87% | 14.18 ms / 9.31% |
| Server burst CPU (avg / peak) | 179.6% / 234.4% | 166.2% / 214.6% | 187.9% / 262.6% | 27.6% / 241.9% | 29.1% / 197.9% | 97.2% / 145.2% | 142.5% / 246.5% |
| Per-process TUI burst CPU (avg / peak) | 28.4% / 159.1% | 26.7% / 139.9% | 34.4% / 154.7% | 6.2% / 194.9% | 5.8% / 187.3% | 23.2% / 118.1% | 22.5% / 152.8% |
| Server RSS (avg / peak) | 30.3 / 63.0 MB | 29.6 / 61.4 MB | 26.3 / 55.4 MB | 31.3 / 45.9 MB | 30.4 / 46.5 MB | 25.3 / 27.9 MB | 33.3 / 47.4 MB |
| Per-process TUI RSS (avg / peak) | 10.7 / 31.5 MB | 9.1 / 28.5 MB | 6.4 / 19.9 MB | 13.2 / 19.4 MB | 13.3 / 18.1 MB | 8.4 / 13.0 MB | 8.8 / 37.8 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 1.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 9.74 ~ 19.61 ms | 8.02 ~ 14.24 ms | 10.73 ~ 40.37 ms | 65.75 ~ 104.65 ms | 60.85 ~ 83.28 ms | 15.47 ~ 21.09 ms | 40.52 ~ 205.41 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 1 / 10 |
| History scroll p80 (2000-turn single / contention peak) | 0.55 / 0.73 ms | 0.40 / 0.51 ms | 0.83 / 3.22 ms | 0.48 / 5.62 ms | 0.41 / 1.87 ms | 0.36 / 1.53 ms | 1.26 / 1.71 ms |
| History scroll p99 (2000-turn single / contention peak) | 1.85 / 2.64 ms | 1.87 / 3.38 ms | 2.99 / 10.29 ms | 2.07 / 17.87 ms | 1.55 / 10.64 ms | 1.89 / 35.88 ms | 2.55 / 121.65 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 2.64 / 6.05 | 3000 |
| 250 | 4 | 19.61 / 21.73 / 21.73 | 0 | 0.73 / 2.01 / 14.42 | 2400 |
| 500 | 3 | 18.09 / 18.09 / 18.09 | 0 | 0.64 / 1.22 / 1.59 | 1800 |
| 1000 | 2 | 15.24 / 15.24 / 15.24 | 0 | 0.62 / 1.49 / 2.45 | 1200 |
| 2000 | 1 | 9.74 / 9.74 / 9.74 | 0 | 0.55 / 1.85 / 1.93 | 600 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.51 / 3.38 / 6.91 | 3000 |
| 250 | 4 | 13.27 / 16.63 / 16.63 | 0 | 0.47 / 2.91 / 6.68 | 2400 |
| 500 | 3 | 14.24 / 14.24 / 14.24 | 0 | 0.40 / 0.71 / 1.50 | 1800 |
| 1000 | 2 | 11.49 / 11.49 / 11.49 | 0 | 0.51 / 1.06 / 1.48 | 1200 |
| 2000 | 1 | 8.02 / 8.02 / 8.02 | 0 | 0.40 / 1.87 / 1.98 | 600 |

</details>

<details>
<summary>Linux i686 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.22 / 9.60 / 21.41 | 3000 |
| 250 | 4 | 40.37 / 41.92 / 41.92 | 0 | 1.91 / 10.29 / 27.85 | 2400 |
| 500 | 3 | 28.68 / 28.68 / 28.68 | 0 | 1.07 / 3.31 / 146.18 | 1800 |
| 1000 | 2 | 15.67 / 15.67 / 15.67 | 0 | 0.91 / 1.99 / 7.30 | 1200 |
| 2000 | 1 | 10.73 / 10.73 / 10.73 | 0 | 0.83 / 2.99 / 3.33 | 600 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.34 / 4.98 / 33.27 | 3000 |
| 250 | 4 | 104.65 / 110.40 / 110.40 | 0 | 5.62 / 17.87 / 167.74 | 2400 |
| 500 | 3 | 104.47 / 104.47 / 104.47 | 0 | 1.25 / 7.63 / 21.40 | 1800 |
| 1000 | 2 | 79.76 / 79.76 / 79.76 | 0 | 0.88 / 3.15 / 10.94 | 1200 |
| 2000 | 1 | 65.75 / 65.75 / 65.75 | 0 | 0.48 / 2.07 / 2.67 | 600 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.21 / 10.64 / 33.79 | 3000 |
| 250 | 4 | 83.28 / 83.64 / 83.64 | 0 | 1.87 / 7.57 / 21.62 | 2400 |
| 500 | 3 | 80.43 / 80.43 / 80.43 | 0 | 0.90 / 3.33 / 9.82 | 1800 |
| 1000 | 2 | 69.43 / 69.43 / 69.43 | 0 | 0.73 / 3.11 / 6.36 | 1200 |
| 2000 | 1 | 60.85 / 60.85 / 60.85 | 0 | 0.41 / 1.55 / 1.72 | 600 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.53 / 35.88 / 95.86 | 3000 |
| 250 | 4 | 18.93 / 19.01 / 19.01 | 0 | 1.21 / 24.99 / 66.27 | 2400 |
| 500 | 3 | 21.09 / 21.09 / 21.09 | 0 | 1.02 / 15.34 / 82.61 | 1800 |
| 1000 | 2 | 15.47 / 15.47 / 15.47 | 0 | 0.55 / 13.60 / 46.51 | 1200 |
| 2000 | 1 | 21.08 / 21.08 / 21.08 | 0 | 0.36 / 1.89 / 4.94 | 600 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.54 / 80.42 / 377.85 | 3000 |
| 250 | 4 | 48.51 / 50.22 / 50.22 | 0 | 1.71 / 121.65 / 292.43 | 2400 |
| 500 | 3 | 205.41 / 205.41 / 205.41 | 1 | 1.69 / 71.39 / 758.69 | 1800 |
| 1000 | 2 | 145.07 / 145.07 / 145.07 | 0 | 1.39 / 17.93 / 137.50 | 1200 |
| 2000 | 1 | 40.52 / 40.52 / 40.52 | 0 | 1.26 / 2.55 / 37.85 | 600 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
