# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-19 (3b6cb3e).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests with tool calls, context compaction, model switching, session resume, and 9,000 randomized scroll frames.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux aarch64 | Linux i686 | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 70.12 ms | 34.80 ms | 29.24 ms | 987.02 ms | 529.57 ms | 561.67 ms | 105.56 ms |
| Warm start (attaching to running server) | 8.33 ms | 9.31 ms | 7.59 ms | 93.61 ms | 97.39 ms | 41.96 ms | 28.37 ms |
| Total wall time (requests) | 28.6s (3850 req) | 30.0s (3850 req) | 26.0s (3850 req) | 340.3s (3850 req) | 347.5s (3850 req) | 47.0s (3850 req) | 65.3s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 12.37 ms / 0.12% | 12.59 ms / 0.13% | 11.41 ms / 0.11% | 24.01 ms / 0.24% | 26.68 ms / 0.27% | 12.18 ms / 0.12% | 25.77 ms / 0.26% |
| TUI CPU cost (ms/req / est. 60fps scroll) | 3.90 ms / 2.16% | 4.56 ms / 2.51% | 4.95 ms / 5.07% | 12.67 ms / 12.14% | 13.78 ms / 12.79% | 5.77 ms / 7.46% | 9.57 ms / 7.07% |
| Server burst CPU (avg / peak) | 174.7% / 229.7% | 169.3% / 219.8% | 178.1% / 249.6% | 27.3% / 179.7% | 29.7% / 223.4% | 104.3% / 158.3% | 156.1% / 239.2% |
| Per-process TUI burst CPU (avg / peak) | 23.2% / 129.9% | 26.8% / 109.9% | 32.6% / 164.4% | 6.2% / 163.8% | 6.6% / 195.2% | 22.4% / 120.4% | 22.8% / 131.7% |
| Server RSS (avg / peak) | 31.2 / 59.0 MB | 27.9 / 58.0 MB | 26.5 / 57.1 MB | 29.7 / 40.2 MB | 27.8 / 41.7 MB | 25.9 / 32.6 MB | 33.3 / 47.6 MB |
| Per-process TUI RSS (avg / peak) | 10.6 / 34.2 MB | 9.1 / 21.3 MB | 6.3 / 10.6 MB | 13.3 / 19.1 MB | 13.5 / 18.4 MB | 8.3 / 12.0 MB | 7.8 / 25.2 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.12% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 5.68 ~ 15.04 ms | 7.03 ~ 17.21 ms | 7.15 ~ 18.16 ms | 72.65 ~ 166.82 ms | 78.56 ~ 123.66 ms | 25.47 ~ 46.03 ms | 18.20 ~ 189.09 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| History scroll p80 (2000-turn single / contention peak) | 0.32 / 0.41 ms | 0.48 / 0.48 ms | 0.42 / 1.44 ms | 0.55 / 3.92 ms | 0.58 / 3.90 ms | 0.76 / 1.95 ms | 0.83 / 1.78 ms |
| History scroll p99 (2000-turn single / contention peak) | 1.31 / 1.49 ms | 0.98 / 2.11 ms | 0.68 / 6.60 ms | 2.00 / 12.65 ms | 2.16 / 10.77 ms | 3.90 / 33.80 ms | 3.57 / 132.70 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.41 / 1.49 / 5.80 | 3000 |
| 250 | 4 | 15.04 / 17.59 / 17.59 | 0 | 0.33 / 1.20 / 3.60 | 2400 |
| 500 | 3 | 13.18 / 13.18 / 13.18 | 0 | 0.32 / 0.66 / 1.77 | 1800 |
| 1000 | 2 | 8.02 / 8.02 / 8.02 | 0 | 0.35 / 0.87 / 1.35 | 1200 |
| 2000 | 1 | 5.68 / 5.68 / 5.68 | 0 | 0.32 / 1.31 / 1.65 | 600 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.42 / 2.11 / 5.93 | 3000 |
| 250 | 4 | 14.09 / 15.19 / 15.19 | 0 | 0.44 / 1.52 / 5.66 | 2400 |
| 500 | 3 | 17.21 / 17.21 / 17.21 | 0 | 0.40 / 0.76 / 186.15 | 1800 |
| 1000 | 2 | 7.88 / 7.88 / 7.88 | 0 | 0.39 / 1.95 / 6.40 | 1200 |
| 2000 | 1 | 7.03 / 7.03 / 7.03 | 0 | 0.48 / 0.98 / 2.41 | 600 |

</details>

<details>
<summary>Linux i686 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.44 / 6.60 / 10.13 | 3000 |
| 250 | 4 | 16.19 / 16.63 / 16.63 | 0 | 0.92 / 4.50 / 18.04 | 2400 |
| 500 | 3 | 18.16 / 18.16 / 18.16 | 0 | 0.74 / 4.08 / 24.24 | 1800 |
| 1000 | 2 | 9.48 / 9.48 / 9.48 | 0 | 0.62 / 2.03 / 3.92 | 1200 |
| 2000 | 1 | 7.15 / 7.15 / 7.15 | 0 | 0.42 / 0.68 / 0.99 | 600 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.92 / 12.65 / 52.75 | 3000 |
| 250 | 4 | 166.82 / 174.20 / 174.20 | 0 | 1.87 / 7.68 / 17.93 | 2400 |
| 500 | 3 | 111.23 / 111.23 / 111.23 | 0 | 1.60 / 5.68 / 12.50 | 1800 |
| 1000 | 2 | 86.47 / 86.47 / 86.47 | 0 | 0.96 / 2.74 / 5.45 | 1200 |
| 2000 | 1 | 72.65 / 72.65 / 72.65 | 0 | 0.55 / 2.00 / 2.38 | 600 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.90 / 10.77 / 29.56 | 3000 |
| 250 | 4 | 123.66 / 127.94 / 127.94 | 0 | 1.63 / 8.71 / 18.35 | 2400 |
| 500 | 3 | 115.44 / 115.44 / 115.44 | 0 | 1.73 / 9.44 / 16.90 | 1800 |
| 1000 | 2 | 88.49 / 88.49 / 88.49 | 0 | 1.08 / 4.48 / 5.28 | 1200 |
| 2000 | 1 | 78.56 / 78.56 / 78.56 | 0 | 0.58 / 2.16 / 3.38 | 600 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.95 / 33.80 / 88.35 | 3000 |
| 250 | 4 | 25.47 / 49.01 / 49.01 | 0 | 1.41 / 33.21 / 101.99 | 2400 |
| 500 | 3 | 25.96 / 25.96 / 25.96 | 0 | 1.37 / 14.24 / 84.19 | 1800 |
| 1000 | 2 | 46.03 / 46.03 / 46.03 | 0 | 0.71 / 7.89 / 23.57 | 1200 |
| 2000 | 1 | 37.12 / 37.12 / 37.12 | 0 | 0.76 / 3.90 / 5.28 | 600 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.78 / 132.70 / 400.63 | 3000 |
| 250 | 4 | 38.17 / 39.10 / 39.10 | 0 | 1.06 / 28.67 / 173.85 | 2400 |
| 500 | 3 | 189.09 / 189.09 / 189.09 | 0 | 0.99 / 13.90 / 299.06 | 1800 |
| 1000 | 2 | 29.77 / 29.77 / 29.77 | 0 | 0.86 / 4.61 / 135.31 | 1200 |
| 2000 | 1 | 18.20 / 18.20 / 18.20 | 0 | 0.83 / 3.57 / 90.26 | 600 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
