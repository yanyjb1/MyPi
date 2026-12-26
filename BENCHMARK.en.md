# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-26 (26734e5).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.3 GB | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.17 ms | 31.48 ms | 76.83 ms | 76.58 ms | 30.39 ms | 1216.08 ms | 584.78 ms | 158.43 ms | 151.46 ms |
| Warm start (attaching to running server) | 8.28 ms | 8.07 ms | 9.07 ms | 9.19 ms | 8.31 ms | 98.94 ms | 76.63 ms | 19.03 ms | 24.19 ms |
| Total wall time (requests) | 25.2s (3850 req) | 37.6s (3850 req) | 28.9s (3850 req) | 40.3s (3850 req) | 39.1s (3850 req) | 403.0s (3850 req) | 248.5s (3850 req) | 51.8s (3850 req) | 105.3s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 9.54 ms / 0.10% | 15.09 ms / 0.15% | 10.71 ms / 0.11% | 16.18 ms / 0.16% | 16.11 ms / 0.16% | 30.14 ms / 0.30% | 19.32 ms / 0.19% | 13.15 ms / 0.13% | 32.89 ms / 0.33% |
| TUI CPU cost (ms/req / steady-60fps core share) | 5.36 ms / 2.74% | 8.59 ms / 5.07% | 5.68 ms / 2.92% | 7.75 ms / 3.97% | 7.85 ms / 4.37% | 13.66 ms / 4.91% | 8.73 ms / 2.94% | 6.77 ms / 3.09% | 15.81 ms / 7.64% |
| Server burst CPU (avg / peak) | 154.1% / 229.8% | 160.3% / 254.7% | 150.3% / 214.8% | 160.3% / 249.5% | 164.6% / 243.4% | 28.7% / 220.1% | 29.9% / 207.0% | 101.2% / 157.8% | 121.8% / 237.9% |
| Per-process TUI burst CPU (avg / peak) | 29.9% / 60.0% | 29.9% / 65.0% | 28.4% / 55.0% | 23.4% / 55.0% | 26.5% / 55.0% | 3.7% / 46.4% | 3.8% / 38.8% | 18.3% / 38.4% | 21.0% / 55.8% |
| Server RSS (avg / peak) | 44.2 / 79.9 MB | 26.7 / 57.2 MB | 38.5 / 70.6 MB | 24.6 / 55.5 MB | 26.0 / 56.1 MB | 29.0 / 47.0 MB | 32.0 / 48.0 MB | 25.0 / 31.7 MB | 32.0 / 44.8 MB |
| Per-process TUI RSS (avg / peak) | 10.7 / 23.6 MB | 7.3 / 10.3 MB | 9.3 / 20.3 MB | 6.5 / 20.1 MB | 6.4 / 8.8 MB | 13.1 / 18.1 MB | 13.4 / 17.6 MB | 7.8 / 14.5 MB | 7.9 / 23.4 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 5.76 ~ 17.34 ms | 7.83 ~ 26.18 ms | 6.68 ~ 20.23 ms | 8.16 ~ 19.75 ms | 9.29 ~ 19.37 ms | 93.92 ~ 123.68 ms | 54.70 ~ 92.80 ms | 11.01 ~ 50.18 ms | 34.29 ~ 65.72 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.45 ms | 0.88 ms | 0.49 ms | 0.82 ms | 0.80 ms | 0.79 ms | 0.50 ms | 1.34 ms | 1.96 ms |
| Isolated scroll p99 (real terminal writes) | 1.47 ms | 2.16 ms | 2.08 ms | 2.63 ms | 2.46 ms | 2.96 ms | 2.06 ms | 6.25 ms | 27.14 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.60 / 5.99 / 12.15 ms | 2.80 / 7.28 / 25.18 ms | 1.01 / 5.52 / 13.66 ms | 1.61 / 4.92 / 10.02 ms | 2.11 / 7.46 / 15.25 ms | 6.96 / 60.44 / 420.25 ms | 4.55 / 37.70 / 223.95 ms | 1.08 / 53.81 / 173.52 ms | 4.35 / 250.85 / 375.92 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.70 / 0.98 / 2.26 | 0.66 / 0.83 | 0.76 / 0.91 / 1.17 | 12598 |
| 250 | 4 | 14.09 / 17.41 / 17.41 | 0 | 0.56 / 1.00 / 2.32 | 0.55 / 0.87 | 0.73 / 0.81 / 0.84 | 5727 |
| 500 | 3 | 17.34 / 17.34 / 17.34 | 0 | 0.52 / 0.93 / 1.35 | 0.51 / 0.90 | 0.67 / 1.07 / 1.77 | 5856 |
| 1000 | 2 | 6.96 / 6.96 / 6.96 | 0 | 0.67 / 1.02 / 1.23 | 0.65 / 0.91 | 0.83 / 1.10 / 1.10 | 12607 |
| 2000 | 1 | 5.76 / 5.76 / 5.76 | 0 | 0.45 / 1.47 / 1.80 | 0.45 / 1.47 | 0.78 / 1.45 / 1.52 | 5261 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.35 / 2.04 / 3.51 | 1.30 / 1.76 | 1.95 / 3.64 / 4.93 | 11442 |
| 250 | 4 | 26.18 / 29.26 / 29.26 | 0 | 1.09 / 2.12 / 2.99 | 1.05 / 1.95 | 1.41 / 1.96 / 2.43 | 5313 |
| 500 | 3 | 20.55 / 20.55 / 20.55 | 0 | 1.04 / 1.96 / 3.03 | 1.01 / 1.90 | 1.56 / 2.37 / 2.75 | 6260 |
| 1000 | 2 | 10.45 / 10.45 / 10.45 | 0 | 0.98 / 1.74 / 3.03 | 0.95 / 1.64 | 1.43 / 1.65 / 1.81 | 13000 |
| 2000 | 1 | 7.83 / 7.83 / 7.83 | 0 | 0.88 / 2.16 / 2.52 | 0.84 / 2.11 | 1.33 / 2.84 / 3.48 | 5273 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.65 / 0.99 / 2.41 | 0.59 / 0.80 | 1.05 / 1.74 / 1.99 | 11475 |
| 250 | 4 | 14.52 / 19.47 / 19.47 | 0 | 0.59 / 0.95 / 4.38 | 0.56 / 0.88 | 0.64 / 0.81 / 0.89 | 6052 |
| 500 | 3 | 20.23 / 20.23 / 20.23 | 0 | 0.59 / 1.04 / 1.88 | 0.56 / 0.94 | 0.74 / 0.84 / 0.86 | 5699 |
| 1000 | 2 | 8.12 / 8.12 / 8.12 | 0 | 0.64 / 0.90 / 1.60 | 0.62 / 0.79 | 1.07 / 1.26 / 1.26 | 12263 |
| 2000 | 1 | 6.68 / 6.68 / 6.68 | 0 | 0.49 / 2.08 / 2.16 | 0.45 / 2.08 | 0.66 / 2.09 / 2.14 | 5408 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.96 / 1.92 / 4.37 | 0.84 / 1.51 | 2.14 / 3.28 / 3.46 | 12471 |
| 250 | 4 | 19.75 / 25.12 / 25.12 | 0 | 0.87 / 1.99 / 3.20 | 0.77 / 1.65 | 1.43 / 2.12 / 3.22 | 6502 |
| 500 | 3 | 19.61 / 19.61 / 19.61 | 0 | 0.86 / 1.98 / 4.67 | 0.77 / 1.76 | 1.00 / 1.66 / 2.02 | 6306 |
| 1000 | 2 | 12.13 / 12.13 / 12.13 | 0 | 1.09 / 2.29 / 2.74 | 0.96 / 1.98 | 2.70 / 3.46 / 3.70 | 12988 |
| 2000 | 1 | 8.16 / 8.16 / 8.16 | 0 | 0.82 / 2.63 / 3.00 | 0.71 / 2.63 | 1.18 / 2.59 / 2.63 | 5330 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.13 / 2.07 / 4.80 | 1.06 / 1.45 | 1.94 / 4.30 / 4.62 | 13579 |
| 250 | 4 | 15.84 / 27.29 / 27.29 | 0 | 0.96 / 1.72 / 3.58 | 0.92 / 1.59 | 1.08 / 1.81 / 2.11 | 5550 |
| 500 | 3 | 19.37 / 19.37 / 19.37 | 0 | 0.87 / 1.77 / 2.58 | 0.85 / 1.69 | 1.12 / 1.63 / 2.27 | 5548 |
| 1000 | 2 | 12.64 / 12.64 / 12.64 | 0 | 0.78 / 1.47 / 2.33 | 0.76 / 1.35 | 1.01 / 1.28 / 1.32 | 12977 |
| 2000 | 1 | 9.29 / 9.29 / 9.29 | 0 | 0.80 / 2.46 / 3.28 | 0.76 / 2.23 | 1.19 / 2.53 / 2.68 | 5174 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.02 / 2.04 / 71.87 | 0.00 / 15.62 | 1.34 / 1.77 / 2.07 | 7897 |
| 250 | 4 | 123.68 / 128.19 / 128.19 | 0 | 1.03 / 1.82 / 89.98 | 0.00 / 15.62 | 1.24 / 1.65 / 1.97 | 5809 |
| 500 | 3 | 113.39 / 113.39 / 113.39 | 0 | 0.94 / 1.90 / 73.71 | 0.00 / 15.62 | 1.23 / 1.60 / 1.85 | 5467 |
| 1000 | 2 | 93.92 / 93.92 / 93.92 | 0 | 1.74 / 6.02 / 83.39 | 0.00 / 15.62 | 3.44 / 11.85 / 13.03 | 13322 |
| 2000 | 1 | 101.73 / 101.73 / 101.73 | 0 | 0.79 / 2.96 / 65.30 | 0.00 / 15.62 | 1.10 / 1.82 / 1.88 | 5885 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.69 / 2.62 / 72.39 | 0.00 / 15.62 | 1.92 / 5.13 / 6.05 | 9768 |
| 250 | 4 | 92.80 / 94.06 / 94.06 | 0 | 0.70 / 1.43 / 55.06 | 0.00 / 15.62 | 0.89 / 1.44 / 1.54 | 5710 |
| 500 | 3 | 86.52 / 86.52 / 86.52 | 0 | 0.61 / 1.23 / 54.03 | 0.00 / 15.62 | 0.70 / 0.91 / 1.10 | 5358 |
| 1000 | 2 | 59.45 / 59.45 / 59.45 | 0 | 0.65 / 0.91 / 48.29 | 0.00 / 15.62 | 1.32 / 1.61 / 1.64 | 13369 |
| 2000 | 1 | 54.70 / 54.70 / 54.70 | 0 | 0.50 / 2.06 / 53.35 | 0.00 / 15.62 | 0.45 / 1.80 / 1.83 | 5814 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 2.04 / 10.23 | 0.58 / 1.41 | 0.80 / 2.26 / 2.95 | 11569 |
| 250 | 4 | 50.18 / 50.72 / 50.72 | 0 | 0.73 / 4.14 / 18.61 | 0.59 / 1.62 | 0.93 / 3.58 / 3.89 | 5882 |
| 500 | 3 | 48.58 / 48.58 / 48.58 | 0 | 0.82 / 6.29 / 13.19 | 0.63 / 1.66 | 5.28 / 11.48 / 14.11 | 5429 |
| 1000 | 2 | 22.35 / 22.35 / 22.35 | 0 | 1.20 / 10.02 / 17.68 | 0.92 / 2.75 | 7.16 / 13.53 / 15.50 | 13114 |
| 2000 | 1 | 11.01 / 11.01 / 11.01 | 0 | 1.34 / 6.25 / 10.63 | 0.98 / 3.61 | 1.13 / 3.17 / 3.52 | 6238 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.66 / 11.64 / 52.36 | 1.65 / 5.35 | 2.17 / 23.34 / 67.83 | 10935 |
| 250 | 4 | 45.29 / 48.61 / 48.61 | 0 | 1.52 / 6.82 / 34.42 | 1.11 / 2.10 | 2.06 / 7.28 / 15.55 | 5535 |
| 500 | 3 | 65.72 / 65.72 / 65.72 | 0 | 2.08 / 19.85 / 132.26 | 1.47 / 2.69 | 10.58 / 61.11 / 134.83 | 5881 |
| 1000 | 2 | 34.29 / 34.29 / 34.29 | 0 | 4.02 / 96.47 / 127.83 | 2.75 / 3.93 | 3.22 / 14.25 / 121.50 | 13915 |
| 2000 | 1 | 34.50 / 34.50 / 34.50 | 0 | 1.96 / 27.14 / 71.89 | 1.65 / 5.37 | 2.43 / 5.85 / 79.07 | 5078 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 2.23 | 1077.3 | 359.1 | 22.8 / 28.8 | 189.8 / 249.2 | 10.0 / 10.6 | 31.3 / 49.9 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 2.18 | 1100.8 | 366.9 | 27.0 / 35.3 | 208.3 / 258.9 | 11.2 / 12.1 | 31.7 / 49.3 | 98 / 133 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 2.79 | 859.4 | 286.5 | 32.6 / 40.2 | 175.2 / 268.4 | 13.7 / 15.0 | 25.8 / 49.8 | 179 / 238 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.10 | 774.5 | 258.2 | 16.6 / 24.1 | 221.6 / 305.5 | 6.8 / 7.3 | 28.8 / 59.8 | 52 / 81 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.09 | 775.9 | 258.6 | 18.8 / 24.3 | 232.5 / 328.5 | 7.6 / 8.2 | 28.8 / 59.8 | 96 / 127 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.17 | 756.8 | 252.3 | 23.2 / 27.3 | 229.1 / 327.9 | 9.2 / 10.2 | 30.7 / 59.2 | 182 / 224 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.02 | 596.8 | 198.9 | 22.0 / 30.1 | 142.6 / 208.7 | 10.6 / 11.8 | 24.9 / 39.9 | 52 / 78 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.71 | 647.6 | 215.9 | 25.3 / 30.7 | 162.9 / 208.9 | 11.7 / 13.1 | 27.6 / 39.8 | 98 / 128 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.51 | 684.1 | 228.0 | 32.2 / 40.4 | 178.7 / 238.7 | 14.1 / 16.0 | 30.0 / 49.7 | 195 / 246 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.18 | 462.9 | 154.3 | 15.7 / 23.1 | 177.6 / 298.3 | 6.3 / 6.6 | 24.3 / 49.6 | 51 / 77 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.73 | 507.5 | 169.2 | 17.9 / 23.3 | 191.8 / 278.9 | 7.2 / 7.7 | 26.7 / 49.8 | 95 / 136 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.52 | 531.3 | 177.1 | 23.0 / 27.4 | 203.5 / 269.3 | 8.9 / 9.8 | 27.8 / 59.5 | 184 / 227 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.71 | 509.0 | 169.7 | 15.4 / 22.8 | 166.6 / 288.6 | 5.6 / 5.9 | 21.4 / 49.4 | 49 / 77 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.22 | 568.8 | 189.6 | 18.1 / 23.8 | 177.1 / 249.1 | 6.3 / 6.8 | 23.4 / 39.8 | 99 / 141 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.01 | 598.4 | 199.5 | 22.7 / 31.4 | 194.7 / 259.0 | 7.8 / 8.6 | 25.3 / 47.9 | 188 / 232 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 18.30 | 131.1 | 43.7 | 22.8 / 27.1 | 113.8 / 354.9 | 14.7 / 15.9 | 9.2 / 93.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 16.08 | 149.2 | 49.7 | 26.2 / 30.2 | 125.9 / 341.7 | 15.9 / 17.2 | 12.0 / 92.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 15.55 | 154.4 | 51.5 | 32.7 / 38.8 | 134.4 / 340.6 | 18.2 / 19.8 | 11.0 / 93.6 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 17.17 | 139.8 | 46.6 | 23.2 / 26.6 | 63.2 / 187.3 | 14.5 / 15.7 | 10.7 / 108.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 15.29 | 157.0 | 52.3 | 27.1 / 32.1 | 75.8 / 248.6 | 16.4 / 17.8 | 12.3 / 109.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 16.10 | 149.1 | 49.7 | 34.7 / 42.6 | 74.0 / 233.0 | 19.7 / 21.2 | 11.8 / 108.5 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 6.68 | 359.3 | 119.8 | 16.4 / 19.7 | 120.2 / 201.3 | 7.2 / 7.7 | 15.9 / 29.9 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.86 | 494.2 | 164.7 | 20.2 / 24.8 | 162.8 / 230.4 | 8.8 / 9.8 | 20.8 / 33.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.46 | 537.7 | 179.2 | 25.0 / 31.3 | 169.9 / 245.6 | 11.1 / 12.2 | 21.5 / 39.0 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 14.56 | 164.8 | 54.9 | 13.5 / 16.1 | 143.7 / 285.0 | 6.1 / 6.7 | 23.8 / 57.1 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 15.14 | 158.6 | 52.9 | 16.5 / 19.3 | 142.6 / 315.1 | 7.4 / 8.5 | 23.4 / 61.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 15.15 | 158.4 | 52.8 | 21.6 / 26.2 | 147.0 / 312.9 | 9.5 / 10.4 | 23.6 / 63.9 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
