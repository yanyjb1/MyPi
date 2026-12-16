# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-16 (d662871).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests with tool calls, context compaction, model switching, session resume, and 9,000 randomized scroll frames.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux aarch64 | Linux i686 | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 32.18 ms | 32.42 ms | 32.09 ms | 638.99 ms | 858.73 ms | 109.88 ms | 115.16 ms |
| Warm start (attaching to running server) | 8.47 ms | 7.74 ms | 9.19 ms | 79.24 ms | 76.43 ms | 33.38 ms | 36.34 ms |
| Total wall time (requests) | 24.4s (3850 req) | 21.4s (3850 req) | 40.7s (3850 req) | 309.2s (3850 req) | 258.6s (3850 req) | 44.7s (3850 req) | 64.1s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 10.66 ms / 0.11% | 8.48 ms / 0.08% | 19.25 ms / 0.19% | 22.00 ms / 0.22% | 18.76 ms / 0.19% | 10.90 ms / 0.11% | 23.05 ms / 0.23% |
| TUI CPU cost (ms/req / est. 60fps scroll) | 4.14 ms / 2.52% | 3.17 ms / 1.72% | 8.38 ms / 9.10% | 10.38 ms / 8.80% | 8.93 ms / 5.49% | 5.18 ms / 6.77% | 8.41 ms / 5.60% |
| Server burst CPU (avg / peak) | 178.1% / 229.8% | 163.1% / 204.8% | 188.3% / 254.6% | 27.5% / 230.0% | 28.1% / 179.8% | 97.1% / 143.0% | 141.8% / 247.9% |
| Per-process TUI burst CPU (avg / peak) | 29.7% / 134.9% | 27.1% / 134.9% | 34.4% / 159.8% | 5.5% / 187.0% | 5.8% / 194.5% | 21.9% / 131.7% | 22.0% / 124.2% |
| Server RSS (avg / peak) | 32.9 / 62.6 MB | 30.3 / 58.7 MB | 25.0 / 56.6 MB | 30.1 / 41.9 MB | 29.2 / 43.2 MB | 24.9 / 26.8 MB | 33.9 / 46.1 MB |
| Per-process TUI RSS (avg / peak) | 10.2 / 29.9 MB | 8.8 / 19.6 MB | 6.2 / 14.5 MB | 13.1 / 18.9 MB | 13.3 / 17.9 MB | 8.5 / 12.7 MB | 8.4 / 28.7 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 5.57 ~ 14.08 ms | 6.20 ~ 8.86 ms | 11.54 ~ 27.66 ms | 64.48 ~ 122.64 ms | 61.20 ~ 102.05 ms | 19.75 ~ 58.74 ms | 31.75 ~ 47.21 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| History scroll p80 (2000-turn single / contention peak) | 0.37 / 0.46 ms | 0.28 / 0.32 ms | 0.85 / 2.68 ms | 0.46 / 4.03 ms | 0.40 / 1.24 ms | 0.40 / 1.38 ms | 0.74 / 1.02 ms |
| History scroll p99 (2000-turn single / contention peak) | 1.29 / 2.08 ms | 1.20 / 2.03 ms | 2.98 / 8.08 ms | 1.55 / 12.13 ms | 1.55 / 5.98 ms | 1.97 / 26.82 ms | 1.35 / 37.10 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 2.08 / 4.75 | 3000 |
| 250 | 4 | 14.08 / 16.05 / 16.05 | 0 | 0.42 / 1.46 / 25.42 | 2400 |
| 500 | 3 | 11.97 / 11.97 / 11.97 | 0 | 0.37 / 0.70 / 2.36 | 1800 |
| 1000 | 2 | 6.83 / 6.83 / 6.83 | 0 | 0.46 / 1.18 / 34.30 | 1200 |
| 2000 | 1 | 5.57 / 5.57 / 5.57 | 0 | 0.37 / 1.29 / 1.42 | 600 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.32 / 2.03 / 4.78 | 3000 |
| 250 | 4 | 8.62 / 10.46 / 10.46 | 0 | 0.29 / 1.33 / 2.99 | 2400 |
| 500 | 3 | 8.86 / 8.86 / 8.86 | 0 | 0.27 / 0.51 / 1.28 | 1800 |
| 1000 | 2 | 6.66 / 6.66 / 6.66 | 0 | 0.27 / 0.71 / 8.20 | 1200 |
| 2000 | 1 | 6.20 / 6.20 / 6.20 | 0 | 0.28 / 1.20 / 1.25 | 600 |

</details>

<details>
<summary>Linux i686 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.68 / 8.08 / 14.70 | 3000 |
| 250 | 4 | 27.66 / 27.93 / 27.93 | 0 | 1.60 / 5.66 / 12.06 | 2400 |
| 500 | 3 | 25.19 / 25.19 / 25.19 | 0 | 0.99 / 2.86 / 98.09 | 1800 |
| 1000 | 2 | 15.68 / 15.68 / 15.68 | 0 | 0.88 / 2.56 / 3.89 | 1200 |
| 2000 | 1 | 11.54 / 11.54 / 11.54 | 0 | 0.85 / 2.98 / 3.24 | 600 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.53 / 9.23 / 27.91 | 3000 |
| 250 | 4 | 122.64 / 131.77 / 131.77 | 0 | 4.03 / 12.13 / 27.59 | 2400 |
| 500 | 3 | 92.41 / 92.41 / 92.41 | 0 | 0.87 / 3.66 / 7.21 | 1800 |
| 1000 | 2 | 83.83 / 83.83 / 83.83 | 0 | 0.81 / 2.58 / 17.41 | 1200 |
| 2000 | 1 | 64.48 / 64.48 / 64.48 | 0 | 0.46 / 1.55 / 1.73 | 600 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.24 / 4.68 / 21.72 | 3000 |
| 250 | 4 | 102.05 / 107.49 / 107.49 | 0 | 1.05 / 5.98 / 13.74 | 2400 |
| 500 | 3 | 76.80 / 76.80 / 76.80 | 0 | 0.84 / 4.01 / 12.76 | 1800 |
| 1000 | 2 | 88.03 / 88.03 / 88.03 | 0 | 0.70 / 4.72 / 6.64 | 1200 |
| 2000 | 1 | 61.20 / 61.20 / 61.20 | 0 | 0.40 / 1.55 / 2.37 | 600 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.24 / 26.82 / 114.54 | 3000 |
| 250 | 4 | 20.84 / 21.32 / 21.32 | 0 | 1.38 / 23.05 / 51.09 | 2400 |
| 500 | 3 | 58.74 / 58.74 / 58.74 | 0 | 0.93 / 16.97 / 42.46 | 1800 |
| 1000 | 2 | 20.85 / 20.85 / 20.85 | 0 | 1.29 / 10.53 / 41.34 | 1200 |
| 2000 | 1 | 19.75 / 19.75 / 19.75 | 0 | 0.40 / 1.97 / 3.36 | 600 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.97 / 37.10 / 397.76 | 3000 |
| 250 | 4 | 46.90 / 55.63 / 55.63 | 0 | 1.02 / 26.71 / 272.73 | 2400 |
| 500 | 3 | 47.21 / 47.21 / 47.21 | 0 | 0.92 / 9.21 / 155.22 | 1800 |
| 1000 | 2 | 33.59 / 33.59 / 33.59 | 0 | 0.88 / 11.56 / 87.42 | 1200 |
| 2000 | 1 | 31.75 / 31.75 / 31.75 | 0 | 0.74 / 1.35 / 4.02 | 600 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
