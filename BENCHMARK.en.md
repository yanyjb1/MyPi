# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-18 (b647c83).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests with tool calls, context compaction, model switching, session resume, and 9,000 randomized scroll frames.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux aarch64 | Linux i686 | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 32.66 ms | 75.28 ms | 301.83 ms | 509.22 ms | 601.82 ms | 114.77 ms | 133.78 ms |
| Warm start (attaching to running server) | 8.31 ms | 9.42 ms | 11.13 ms | 68.34 ms | 78.44 ms | 32.63 ms | 52.76 ms |
| Total wall time (requests) | 23.6s (3850 req) | 30.1s (3850 req) | 41.8s (3850 req) | 243.1s (3850 req) | 322.2s (3850 req) | 33.0s (3850 req) | 67.7s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 10.18 ms / 0.10% | 12.72 ms / 0.13% | 19.67 ms / 0.20% | 16.69 ms / 0.17% | 24.74 ms / 0.25% | 7.18 ms / 0.07% | 27.19 ms / 0.27% |
| TUI CPU cost (ms/req / est. 60fps scroll) | 3.99 ms / 2.48% | 4.65 ms / 2.55% | 8.65 ms / 10.69% | 7.90 ms / 6.50% | 13.24 ms / 18.02% | 3.88 ms / 4.73% | 10.81 ms / 8.19% |
| Server burst CPU (avg / peak) | 176.2% / 229.8% | 170.9% / 214.8% | 188.6% / 254.5% | 26.6% / 179.0% | 29.6% / 226.1% | 88.4% / 138.4% | 158.7% / 252.4% |
| Per-process TUI burst CPU (avg / peak) | 29.3% / 139.9% | 27.8% / 129.9% | 34.9% / 184.7% | 5.3% / 171.5% | 6.8% / 179.6% | 22.1% / 131.2% | 24.8% / 159.6% |
| Server RSS (avg / peak) | 31.1 / 63.8 MB | 30.2 / 60.2 MB | 26.5 / 56.6 MB | 29.6 / 44.1 MB | 28.3 / 41.1 MB | 28.7 / 31.2 MB | 34.0 / 48.6 MB |
| Per-process TUI RSS (avg / peak) | 10.4 / 25.5 MB | 9.1 / 30.6 MB | 6.2 / 15.4 MB | 13.2 / 19.1 MB | 13.5 / 18.7 MB | 8.4 / 11.7 MB | 7.8 / 24.2 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 5.85 ~ 10.29 ms | 6.84 ~ 11.67 ms | 10.84 ~ 33.42 ms | 53.27 ~ 77.72 ms | 68.03 ~ 104.29 ms | 8.70 ~ 22.49 ms | 35.27 ~ 58.21 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| History scroll p80 (2000-turn single / contention peak) | 0.35 / 0.47 ms | 0.40 / 0.45 ms | 0.83 / 2.79 ms | 0.35 / 1.66 ms | 0.74 / 4.29 ms | 0.31 / 1.03 ms | 0.65 / 1.62 ms |
| History scroll p99 (2000-turn single / contention peak) | 1.32 / 3.55 ms | 1.81 / 3.38 ms | 2.92 / 10.81 ms | 1.25 / 6.14 ms | 3.23 / 19.27 ms | 1.51 / 21.80 ms | 1.94 / 131.75 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.47 / 3.55 / 13.05 | 3000 |
| 250 | 4 | 8.64 / 11.73 / 11.73 | 0 | 0.41 / 1.53 / 3.31 | 2400 |
| 500 | 3 | 10.29 / 10.29 / 10.29 | 0 | 0.37 / 0.67 / 1.47 | 1800 |
| 1000 | 2 | 9.68 / 9.68 / 9.68 | 0 | 0.41 / 0.79 / 2.11 | 1200 |
| 2000 | 1 | 5.85 / 5.85 / 5.85 | 0 | 0.35 / 1.32 / 1.36 | 600 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 3.38 / 81.77 | 3000 |
| 250 | 4 | 11.67 / 12.46 / 12.46 | 0 | 0.43 / 1.59 / 3.11 | 2400 |
| 500 | 3 | 11.18 / 11.18 / 11.18 | 0 | 0.40 / 1.07 / 5.66 | 1800 |
| 1000 | 2 | 8.38 / 8.38 / 8.38 | 0 | 0.40 / 0.66 / 32.30 | 1200 |
| 2000 | 1 | 6.84 / 6.84 / 6.84 | 0 | 0.40 / 1.81 / 1.93 | 600 |

</details>

<details>
<summary>Linux i686 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.79 / 8.25 / 12.83 | 3000 |
| 250 | 4 | 22.56 / 25.47 / 25.47 | 0 | 2.38 / 10.81 / 25.57 | 2400 |
| 500 | 3 | 33.42 / 33.42 / 33.42 | 0 | 1.09 / 3.47 / 44.87 | 1800 |
| 1000 | 2 | 14.71 / 14.71 / 14.71 | 0 | 1.01 / 2.32 / 9.99 | 1200 |
| 2000 | 1 | 10.84 / 10.84 / 10.84 | 0 | 0.83 / 2.92 / 3.24 | 600 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.32 / 5.17 / 23.50 | 3000 |
| 250 | 4 | 71.45 / 76.68 / 76.68 | 0 | 1.66 / 6.14 / 16.57 | 2400 |
| 500 | 3 | 77.72 / 77.72 / 77.72 | 0 | 0.79 / 3.01 / 5.49 | 1800 |
| 1000 | 2 | 66.57 / 66.57 / 66.57 | 0 | 0.64 / 3.89 / 9.08 | 1200 |
| 2000 | 1 | 53.27 / 53.27 / 53.27 | 0 | 0.35 / 1.25 / 1.34 | 600 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 4.29 / 19.27 / 108.52 | 3000 |
| 250 | 4 | 104.29 / 111.38 / 111.38 | 0 | 3.20 / 10.23 / 16.97 | 2400 |
| 500 | 3 | 96.00 / 96.00 / 96.00 | 0 | 2.14 / 9.72 / 17.63 | 1800 |
| 1000 | 2 | 84.23 / 84.23 / 84.23 | 0 | 0.98 / 3.93 / 6.87 | 1200 |
| 2000 | 1 | 68.03 / 68.03 / 68.03 | 0 | 0.74 / 3.23 / 4.53 | 600 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.03 / 21.80 / 69.99 | 3000 |
| 250 | 4 | 17.39 / 20.46 / 20.46 | 0 | 1.02 / 19.86 / 75.25 | 2400 |
| 500 | 3 | 22.49 / 22.49 / 22.49 | 0 | 0.69 / 8.97 / 76.81 | 1800 |
| 1000 | 2 | 8.70 / 8.70 / 8.70 | 0 | 0.74 / 6.88 / 15.15 | 1200 |
| 2000 | 1 | 14.35 / 14.35 / 14.35 | 0 | 0.31 / 1.51 / 1.66 | 600 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Scroll p80 / p99 / max (ms) | Scroll Samples |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.62 / 131.75 / 379.15 | 3000 |
| 250 | 4 | 42.87 / 47.50 / 47.50 | 0 | 1.51 / 61.09 / 159.20 | 2400 |
| 500 | 3 | 58.21 / 58.21 / 58.21 | 0 | 1.41 / 33.15 / 153.56 | 1800 |
| 1000 | 2 | 38.61 / 38.61 / 38.61 | 0 | 0.82 / 4.85 / 205.33 | 1200 |
| 2000 | 1 | 35.27 / 35.27 / 35.27 | 0 | 0.65 / 1.94 / 2.39 | 600 |

</details>

Run `mypi --bench --quick` locally to benchmark your own machine, or `mypi --bench` for the full suite (up to 16,000 turns).
