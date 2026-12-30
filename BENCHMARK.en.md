# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-30 (9c98ba4).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.59 ms | 30.31 ms | 30.70 ms | 27.87 ms | 28.45 ms | 150.81 ms | 223.01 ms | 268.11 ms | 112.60 ms |
| Warm start (attaching to running server) | 10.80 ms | 9.48 ms | 9.88 ms | 7.27 ms | 7.74 ms | 66.24 ms | 92.18 ms | 56.53 ms | 61.70 ms |
| Total wall time (requests) | 51.5s (3850 req) | 85.7s (3850 req) | 36.4s (3850 req) | 87.1s (3850 req) | 56.5s (3850 req) | 264.5s (3850 req) | 443.6s (3850 req) | 63.9s (3850 req) | 112.9s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 27.48 ms / 0.27% | 52.74 ms / 0.53% | 16.40 ms / 0.16% | 64.83 ms / 0.65% | 34.35 ms / 0.34% | 27.49 ms / 0.27% | 53.27 ms / 0.53% | 16.66 ms / 0.17% | 49.73 ms / 0.50% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.81 ms / 3.17% | 11.31 ms / 4.28% | 5.62 ms / 2.41% | 5.27 ms / 2.17% | 7.08 ms / 3.10% | 7.16 ms / 1.66% | 13.72 ms / 3.77% | 5.94 ms / 2.44% | 17.98 ms / 7.24% |
| Server burst CPU (avg / peak) | 210.9% / 294.5% | 240.8% / 342.6% | 180.1% / 259.7% | 291.2% / 393.7% | 239.8% / 353.4% | 40.1% / 152.6% | 46.5% / 160.5% | 104.6% / 190.1% | 173.2% / 352.8% |
| Per-process TUI burst CPU (avg / peak) | 21.3% / 54.9% | 17.2% / 64.9% | 22.4% / 55.0% | 6.3% / 30.0% | 16.2% / 45.0% | 3.7% / 39.0% | 4.0% / 46.5% | 13.2% / 34.8% | 21.1% / 102.5% |
| Server RSS (avg / peak) | 45.0 / 79.9 MB | 27.4 / 64.4 MB | 42.9 / 75.8 MB | 26.6 / 63.0 MB | 26.3 / 61.0 MB | 41.3 / 56.2 MB | 30.5 / 48.3 MB | 17.7 / 32.5 MB | 35.7 / 50.5 MB |
| Per-process TUI RSS (avg / peak) | 11.3 / 17.8 MB | 7.9 / 13.5 MB | 9.8 / 16.2 MB | 6.8 / 12.2 MB | 6.9 / 12.4 MB | 14.2 / 22.7 MB | 13.6 / 20.6 MB | 10.8 / 17.9 MB | 11.8 / 46.0 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 1.60% | 0.00% / 0.00% | 0.11% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 8.76 ~ 19.28 ms | 11.39 ~ 26.61 ms | 6.57 ~ 16.45 ms | 5.27 ~ 11.92 ms | 8.04 ~ 15.08 ms | 55.12 ~ 81.23 ms | 75.08 ~ 141.26 ms | 14.79 ~ 36.94 ms | 27.47 ~ 95.54 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.69 ms | 0.79 ms | 0.42 ms | 0.48 ms | 0.62 ms | 0.26 ms | 0.61 ms | 0.46 ms | 1.93 ms |
| Isolated scroll p99 (real terminal writes) | 2.52 ms | 3.96 ms | 2.59 ms | 2.69 ms | 2.64 ms | 1.26 ms | 2.74 ms | 3.50 ms | 5.77 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.84 / 6.99 / 19.98 ms | 2.40 / 10.63 / 20.54 ms | 1.17 / 4.81 / 11.58 ms | 0.83 / 3.77 / 10.48 ms | 1.60 / 6.15 / 17.01 ms | 0.69 / 18.21 / 262.41 ms | 1.45 / 42.24 / 248.71 ms | 0.96 / 17.09 / 250.35 ms | 2.55 / 126.56 / 250.98 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.64 / 1.49 / 3.96 | 0.64 / 1.48 | 2.03 / 3.40 / 3.49 | 6800 |
| 250 | 4 | 18.07 / 20.53 / 20.53 | 0 | 0.70 / 1.58 / 2.17 | 0.70 / 1.49 | 1.26 / 1.73 / 2.24 | 8800 |
| 500 | 3 | 19.28 / 19.28 / 19.28 | 0 | 0.72 / 1.75 / 2.64 | 0.71 / 1.66 | 0.62 / 1.53 / 1.84 | 6880 |
| 1000 | 2 | 11.32 / 11.32 / 11.32 | 0 | 0.60 / 1.37 / 2.80 | 0.60 / 1.36 | 2.63 / 3.35 / 3.41 | 8511 |
| 2000 | 1 | 8.76 / 8.76 / 8.76 | 0 | 0.69 / 2.52 / 3.70 | 0.68 / 2.49 | 1.94 / 3.04 / 3.65 | 5287 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.89 / 2.87 / 9.14 | 0.86 / 2.85 | 4.42 / 8.64 / 9.69 | 6692 |
| 250 | 4 | 26.61 / 27.95 / 27.95 | 0 | 0.90 / 2.52 / 5.90 | 0.86 / 2.28 | 3.40 / 3.73 / 3.85 | 8185 |
| 500 | 3 | 25.82 / 25.82 / 25.82 | 0 | 0.99 / 3.21 / 5.66 | 0.94 / 2.99 | 1.96 / 4.57 / 5.09 | 6173 |
| 1000 | 2 | 15.20 / 15.20 / 15.20 | 0 | 0.92 / 3.11 / 6.58 | 0.88 / 3.08 | 3.84 / 5.28 / 6.00 | 6599 |
| 2000 | 1 | 11.39 / 11.39 / 11.39 | 0 | 0.79 / 3.96 / 5.70 | 0.78 / 3.97 | 1.25 / 3.92 / 4.48 | 5616 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 1.16 / 2.87 | 0.44 / 1.03 | 1.33 / 2.53 / 2.60 | 6917 |
| 250 | 4 | 16.45 / 19.07 / 19.07 | 0 | 0.44 / 1.12 / 1.96 | 0.42 / 1.04 | 1.22 / 1.66 / 2.26 | 8228 |
| 500 | 3 | 13.88 / 13.88 / 13.88 | 0 | 0.57 / 1.36 / 2.20 | 0.50 / 1.17 | 0.83 / 1.41 / 1.98 | 6680 |
| 1000 | 2 | 9.48 / 9.48 / 9.48 | 0 | 0.41 / 1.22 / 2.76 | 0.40 / 1.04 | 2.18 / 2.71 / 2.76 | 8657 |
| 2000 | 1 | 6.57 / 6.57 / 6.57 | 0 | 0.42 / 2.59 / 3.05 | 0.42 / 2.60 | 1.06 / 2.53 / 2.60 | 5461 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.46 / 1.51 / 3.98 | 0.41 / 1.43 | 3.53 / 4.21 / 6.02 | 6890 |
| 250 | 4 | 11.92 / 18.74 / 18.74 | 0 | 0.44 / 1.26 / 4.15 | 0.40 / 1.06 | 1.76 / 3.85 / 4.83 | 8265 |
| 500 | 3 | 10.30 / 10.30 / 10.30 | 0 | 0.49 / 1.69 / 3.35 | 0.45 / 1.62 | 1.33 / 3.40 / 3.80 | 6846 |
| 1000 | 2 | 8.76 / 8.76 / 8.76 | 0 | 0.48 / 1.97 / 3.89 | 0.44 / 1.67 | 1.47 / 3.92 / 4.28 | 6667 |
| 2000 | 1 | 5.27 / 5.27 / 5.27 | 0 | 0.48 / 2.69 / 3.40 | 0.43 / 2.69 | 1.43 / 4.17 / 4.66 | 5586 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.64 / 1.45 / 3.28 | 0.62 / 1.41 | 2.44 / 4.29 / 4.33 | 6845 |
| 250 | 4 | 15.08 / 15.16 / 15.16 | 0 | 0.64 / 1.47 / 3.08 | 0.62 / 1.38 | 1.47 / 2.99 / 3.11 | 8210 |
| 500 | 3 | 13.90 / 13.90 / 13.90 | 0 | 0.71 / 1.84 / 2.69 | 0.68 / 1.72 | 1.93 / 2.62 / 3.63 | 6634 |
| 1000 | 2 | 9.27 / 9.27 / 9.27 | 0 | 0.63 / 1.82 / 3.86 | 0.62 / 1.74 | 3.28 / 4.53 / 4.67 | 8742 |
| 2000 | 1 | 8.04 / 8.04 / 8.04 | 0 | 0.62 / 2.64 / 2.97 | 0.60 / 2.64 | 0.90 / 2.04 / 2.27 | 4858 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.35 / 0.89 / 50.51 | 0.00 / 15.62 | 1.08 / 2.96 / 3.36 | 5734 |
| 250 | 4 | 81.23 / 85.25 / 85.25 | 0 | 0.37 / 0.99 / 53.06 | 0.00 / 15.62 | 1.16 / 1.64 / 1.66 | 7481 |
| 500 | 3 | 73.44 / 73.44 / 73.44 | 0 | 0.46 / 1.16 / 53.48 | 0.00 / 15.62 | 1.03 / 1.47 / 1.54 | 5418 |
| 1000 | 2 | 63.28 / 63.28 / 63.28 | 0 | 0.33 / 1.09 / 55.83 | 0.00 / 15.62 | 0.52 / 1.00 / 1.40 | 6212 |
| 2000 | 1 | 55.12 / 55.12 / 55.12 | 0 | 0.26 / 1.26 / 52.65 | 0.00 / 15.62 | 0.84 / 1.26 / 1.38 | 4944 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.77 / 1.50 / 71.40 | 0.00 / 15.62 | 1.87 / 4.67 / 4.99 | 6216 |
| 250 | 4 | 141.26 / 149.52 / 149.52 | 0 | 0.85 / 2.60 / 93.68 | 0.00 / 15.62 | 2.19 / 3.45 / 3.47 | 6873 |
| 500 | 3 | 132.19 / 132.19 / 132.19 | 0 | 0.82 / 2.10 / 74.04 | 0.00 / 15.62 | 1.25 / 2.28 / 2.71 | 5369 |
| 1000 | 2 | 95.55 / 95.55 / 95.55 | 0 | 0.79 / 2.13 / 68.59 | 0.00 / 15.62 | 1.41 / 2.82 / 3.05 | 6421 |
| 2000 | 1 | 75.08 / 75.08 / 75.08 | 0 | 0.61 / 2.74 / 66.35 | 0.00 / 15.62 | 0.64 / 1.61 / 1.63 | 5378 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.58 / 1.49 / 11.99 | 0.47 / 1.14 | 1.83 / 4.03 / 4.56 | 6887 |
| 250 | 4 | 24.80 / 27.13 / 27.13 | 0 | 0.59 / 1.43 / 11.40 | 0.48 / 1.12 | 0.93 / 2.20 / 2.65 | 7718 |
| 500 | 3 | 36.94 / 36.94 / 36.94 | 0 | 0.52 / 1.42 / 14.75 | 0.47 / 1.32 | 0.60 / 1.19 / 1.50 | 6135 |
| 1000 | 2 | 17.32 / 17.32 / 17.32 | 0 | 0.80 / 1.88 / 10.31 | 0.72 / 1.75 | 2.50 / 5.27 / 5.78 | 8422 |
| 2000 | 1 | 14.79 / 14.79 / 14.79 | 0 | 0.46 / 3.50 / 10.19 | 0.35 / 1.87 | 0.83 / 1.69 / 2.90 | 5687 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.84 / 4.05 / 30.43 | 1.42 / 3.02 | 4.49 / 6.94 / 7.40 | 6814 |
| 250 | 4 | 57.84 / 59.75 / 59.75 | 0 | 2.04 / 4.21 / 42.70 | 1.52 / 2.51 | 3.14 / 5.90 / 7.26 | 8450 |
| 500 | 3 | 95.54 / 95.54 / 95.54 | 0 | 1.96 / 5.16 / 18.53 | 1.50 / 3.16 | 3.83 / 5.34 / 5.50 | 5915 |
| 1000 | 2 | 34.55 / 34.55 / 34.55 | 0 | 1.99 / 4.07 / 21.06 | 1.49 / 2.68 | 5.05 / 7.30 / 10.10 | 8448 |
| 2000 | 1 | 27.47 / 27.47 / 27.47 | 0 | 1.93 / 5.77 / 14.05 | 1.51 / 5.04 | 5.39 / 10.37 / 11.07 | 5966 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.42 | 543.1 | 181.0 | 24.5 / 30.5 | 217.9 / 266.5 | 14.1 / 15.5 | 30.1 / 59.6 | 51 / 75 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.46 | 538.5 | 179.5 | 28.1 / 33.6 | 224.1 / 280.3 | 15.6 / 17.5 | 30.0 / 49.7 | 100 / 126 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.62 | 519.8 | 173.3 | 35.1 / 40.4 | 235.7 / 293.5 | 18.2 / 21.0 | 30.6 / 49.6 | 191 / 218 | 131 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 6.95 | 345.1 | 115.0 | 18.1 / 25.5 | 254.3 / 308.6 | 9.5 / 10.1 | 21.9 / 49.8 | 52 / 74 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 6.39 | 375.8 | 125.3 | 20.6 / 25.6 | 260.2 / 336.9 | 10.2 / 10.6 | 23.7 / 49.8 | 96 / 126 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 6.32 | 379.6 | 126.5 | 25.5 / 31.0 | 246.6 / 320.8 | 11.7 / 12.5 | 25.0 / 48.9 | 191 / 228 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.12 | 583.0 | 194.3 | 23.0 / 31.2 | 169.4 / 209.3 | 12.9 / 14.3 | 26.4 / 49.8 | 52 / 77 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.07 | 589.8 | 196.6 | 26.9 / 30.9 | 174.5 / 229.1 | 14.3 / 16.2 | 26.3 / 39.8 | 98 / 126 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.22 | 569.1 | 189.7 | 33.7 / 40.4 | 188.0 / 248.6 | 16.7 / 19.1 | 28.0 / 59.2 | 183 / 226 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.01 | 478.8 | 159.6 | 17.1 / 24.4 | 241.3 / 318.2 | 8.6 / 9.0 | 13.6 / 29.9 | 52 / 82 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.73 | 507.0 | 169.0 | 20.6 / 25.6 | 258.9 / 338.6 | 9.4 / 9.9 | 14.4 / 39.9 | 99 / 124 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.57 | 524.8 | 174.9 | 25.0 / 30.1 | 259.5 / 318.2 | 11.0 / 11.9 | 15.2 / 29.9 | 172 / 234 | 131 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.02 | 477.9 | 159.3 | 16.5 / 24.2 | 199.8 / 298.1 | 7.6 / 7.9 | 17.1 / 39.8 | 52 / 82 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.44 | 540.2 | 180.1 | 19.6 / 25.0 | 214.4 / 271.1 | 8.3 / 8.8 | 19.4 / 39.9 | 96 / 133 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.24 | 566.1 | 188.7 | 23.8 / 30.7 | 231.1 / 283.7 | 9.8 / 10.6 | 21.2 / 49.4 | 177 / 237 | 131 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 55.86 | 43.0 | 14.3 | 24.8 / 28.8 | 19.5 / 187.0 | 16.6 / 17.7 | 2.1 / 62.8 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.63 | 128.8 | 42.9 | 28.6 / 32.8 | 58.0 / 217.4 | 17.7 / 18.8 | 6.5 / 92.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 18.28 | 131.3 | 43.8 | 35.8 / 42.3 | 60.3 / 265.2 | 20.5 / 21.7 | 7.0 / 108.7 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 25.99 | 92.3 | 30.8 | 23.9 / 26.8 | 85.0 / 374.4 | 15.7 / 16.7 | 11.8 / 109.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 21.38 | 112.3 | 37.4 | 27.5 / 32.4 | 104.5 / 322.4 | 16.9 / 18.1 | 14.3 / 108.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 21.65 | 110.9 | 37.0 | 34.6 / 41.0 | 105.3 / 416.9 | 20.2 / 21.9 | 14.5 / 113.3 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.38 | 325.2 | 108.4 | 16.5 / 19.8 | 110.6 / 227.9 | 9.0 / 9.7 | 13.5 / 25.8 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.93 | 487.1 | 162.4 | 20.8 / 24.2 | 160.3 / 202.9 | 9.9 / 11.2 | 20.1 / 30.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.43 | 541.4 | 180.5 | 26.7 / 33.0 | 167.1 / 216.9 | 12.6 / 13.9 | 21.0 / 35.8 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 13.78 | 174.2 | 58.1 | 14.2 / 16.3 | 162.5 / 265.0 | 7.2 / 7.6 | 26.2 / 50.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 12.72 | 188.7 | 62.9 | 16.9 / 19.4 | 183.1 / 341.1 | 8.5 / 9.8 | 29.0 / 52.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 13.14 | 182.6 | 60.9 | 22.6 / 26.6 | 184.9 / 329.8 | 10.3 / 11.1 | 28.6 / 62.2 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
