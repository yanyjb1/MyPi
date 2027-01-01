# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-01 (3de5b7b).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.06 ms | 50.65 ms | 30.97 ms | 29.53 ms | 30.12 ms | 195.19 ms | 147.71 ms | 126.86 ms | 263.42 ms |
| Warm start (attaching to running server) | 10.29 ms | 9.67 ms | 10.29 ms | 9.08 ms | 9.21 ms | 70.96 ms | 59.94 ms | 31.28 ms | 36.65 ms |
| Total wall time (requests) | 49.1s (3850 req) | 89.1s (3850 req) | 37.9s (3850 req) | 102.1s (3850 req) | 92.1s (3850 req) | 333.4s (3850 req) | 271.6s (3850 req) | 68.1s (3850 req) | 99.6s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 25.95 ms / 0.26% | 55.69 ms / 0.56% | 17.16 ms / 0.17% | 72.11 ms / 0.72% | 58.90 ms / 0.59% | 36.00 ms / 0.36% | 29.20 ms / 0.29% | 19.44 ms / 0.19% | 43.15 ms / 0.43% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.93 ms / 3.28% | 11.54 ms / 4.30% | 5.69 ms / 2.38% | 7.55 ms / 3.09% | 11.75 ms / 4.94% | 9.68 ms / 2.46% | 7.99 ms / 2.03% | 6.74 ms / 2.65% | 15.26 ms / 6.15% |
| Server burst CPU (avg / peak) | 209.1% / 294.2% | 244.4% / 344.0% | 181.1% / 263.8% | 275.5% / 379.1% | 249.9% / 354.0% | 41.6% / 153.5% | 41.5% / 148.8% | 112.9% / 197.1% | 171.8% / 286.1% |
| Per-process TUI burst CPU (avg / peak) | 22.6% / 64.9% | 16.7% / 54.9% | 22.3% / 50.0% | 8.1% / 35.0% | 16.8% / 59.9% | 4.1% / 46.7% | 3.8% / 39.0% | 13.7% / 38.7% | 20.6% / 62.7% |
| Server RSS (avg / peak) | 44.5 / 79.1 MB | 27.7 / 59.7 MB | 44.0 / 78.9 MB | 28.4 / 63.4 MB | 27.5 / 61.5 MB | 26.0 / 40.4 MB | 25.4 / 40.1 MB | 19.0 / 34.9 MB | 38.8 / 52.1 MB |
| Per-process TUI RSS (avg / peak) | 11.2 / 17.4 MB | 7.7 / 13.6 MB | 9.7 / 16.6 MB | 6.6 / 12.5 MB | 6.8 / 12.3 MB | 5.5 / 15.4 MB | 5.5 / 14.2 MB | 10.2 / 16.3 MB | 12.2 / 45.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.11% / 0.09% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 7.92 ~ 20.44 ms | 9.95 ~ 21.06 ms | 6.90 ~ 12.82 ms | 6.56 ~ 14.08 ms | 9.20 ~ 22.85 ms | 55.79 ~ 91.50 ms | 50.85 ~ 83.98 ms | 12.91 ~ 42.23 ms | 18.77 ~ 85.53 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.77 ms | 0.89 ms | 0.43 ms | 0.65 ms | 1.03 ms | 0.36 ms | 0.35 ms | 0.78 ms | 1.88 ms |
| Isolated scroll p99 (real terminal writes) | 2.83 ms | 5.26 ms | 2.64 ms | 3.49 ms | 4.18 ms | 1.83 ms | 1.53 ms | 2.03 ms | 5.95 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.96 / 6.75 / 15.55 ms | 2.35 / 8.29 / 30.00 ms | 1.06 / 4.83 / 9.00 ms | 1.13 / 5.20 / 14.42 ms | 2.67 / 10.02 / 17.73 ms | 0.88 / 33.52 / 239.67 ms | 0.78 / 31.70 / 156.60 ms | 0.75 / 14.81 / 183.08 ms | 2.68 / 116.78 / 252.43 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.67 / 1.26 / 3.21 | 0.66 / 1.24 | 2.54 / 3.42 / 3.54 | 6978 |
| 250 | 4 | 20.44 / 21.18 / 21.18 | 0 | 0.71 / 1.27 / 2.12 | 0.70 / 1.21 | 1.15 / 1.50 / 2.16 | 8139 |
| 500 | 3 | 17.39 / 17.39 / 17.39 | 0 | 0.77 / 1.88 / 2.70 | 0.75 / 1.80 | 1.95 / 2.37 / 2.70 | 6131 |
| 1000 | 2 | 10.93 / 10.93 / 10.93 | 0 | 0.69 / 1.59 / 2.63 | 0.69 / 1.59 | 2.55 / 3.57 / 3.81 | 8545 |
| 2000 | 1 | 7.92 / 7.92 / 7.92 | 0 | 0.77 / 2.83 / 4.20 | 0.76 / 2.83 | 1.12 / 2.30 / 2.44 | 5955 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.87 / 2.74 / 9.15 | 0.85 / 2.61 | 5.13 / 8.57 / 9.62 | 6834 |
| 250 | 4 | 16.41 / 18.85 / 18.85 | 0 | 0.93 / 2.61 / 5.82 | 0.89 / 2.32 | 3.37 / 3.48 / 3.58 | 8577 |
| 500 | 3 | 21.06 / 21.06 / 21.06 | 0 | 0.94 / 3.59 / 6.95 | 0.90 / 3.30 | 2.87 / 4.42 / 4.96 | 6225 |
| 1000 | 2 | 16.51 / 16.51 / 16.51 | 0 | 0.82 / 2.65 / 6.36 | 0.80 / 2.47 | 7.40 / 10.24 / 10.36 | 8990 |
| 2000 | 1 | 9.95 / 9.95 / 9.95 | 0 | 0.89 / 5.26 / 8.44 | 0.88 / 5.27 | 0.16 / 0.21 / 0.25 | 5510 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 1.23 / 2.65 | 0.43 / 1.12 | 2.08 / 2.57 / 2.63 | 6872 |
| 250 | 4 | 10.71 / 11.74 / 11.74 | 0 | 0.43 / 1.08 / 1.80 | 0.41 / 0.81 | 1.22 / 1.27 / 1.97 | 8300 |
| 500 | 3 | 12.82 / 12.82 / 12.82 | 0 | 0.50 / 1.39 / 2.40 | 0.47 / 1.15 | 1.08 / 1.70 / 2.75 | 6197 |
| 1000 | 2 | 8.48 / 8.48 / 8.48 | 0 | 0.42 / 1.38 / 2.39 | 0.41 / 1.25 | 2.25 / 2.74 / 2.75 | 8779 |
| 2000 | 1 | 6.90 / 6.90 / 6.90 | 0 | 0.43 / 2.64 / 3.14 | 0.43 / 2.64 | 1.21 / 2.63 / 2.69 | 5933 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.66 / 1.95 / 5.48 | 0.59 / 1.92 | 4.62 / 6.05 / 6.15 | 7002 |
| 250 | 4 | 14.08 / 18.04 / 18.04 | 0 | 0.63 / 1.55 / 3.86 | 0.57 / 1.33 | 2.15 / 2.27 / 2.38 | 8089 |
| 500 | 3 | 13.96 / 13.96 / 13.96 | 0 | 0.72 / 2.71 / 4.71 | 0.64 / 2.47 | 2.79 / 5.29 / 6.45 | 7258 |
| 1000 | 2 | 8.83 / 8.83 / 8.83 | 0 | 0.65 / 2.32 / 4.73 | 0.59 / 2.23 | 2.76 / 5.36 / 5.37 | 6739 |
| 2000 | 1 | 6.56 / 6.56 / 6.56 | 0 | 0.65 / 3.49 / 4.41 | 0.57 / 3.38 | 0.98 / 3.66 / 3.94 | 5708 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.04 / 2.38 / 6.22 | 1.02 / 2.31 | 3.43 / 6.45 / 6.72 | 6788 |
| 250 | 4 | 22.42 / 25.69 / 25.69 | 0 | 1.02 / 2.12 / 4.76 | 0.99 / 1.99 | 2.27 / 2.42 / 2.58 | 8590 |
| 500 | 3 | 22.85 / 22.85 / 22.85 | 0 | 1.08 / 2.71 / 4.08 | 1.06 / 2.68 | 1.69 / 3.22 / 3.56 | 5955 |
| 1000 | 2 | 14.32 / 14.32 / 14.32 | 0 | 1.06 / 3.03 / 4.22 | 1.03 / 3.00 | 0.95 / 2.86 / 3.74 | 6810 |
| 2000 | 1 | 9.20 / 9.20 / 9.20 | 0 | 1.03 / 4.18 / 6.30 | 1.02 / 4.18 | 3.82 / 4.84 / 5.54 | 5755 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.49 / 1.19 / 55.18 | 0.50 / 1.19 | 0.62 / 0.95 / 1.16 | 5964 |
| 250 | 4 | 91.50 / 94.68 / 94.68 | 0 | 0.54 / 1.43 / 59.25 | 0.53 / 1.33 | 1.59 / 1.87 / 1.98 | 6883 |
| 500 | 3 | 85.57 / 85.57 / 85.57 | 0 | 0.56 / 1.46 / 59.35 | 0.55 / 1.45 | 1.08 / 1.72 / 1.75 | 5276 |
| 1000 | 2 | 74.16 / 74.16 / 74.16 | 0 | 0.52 / 1.46 / 56.12 | 0.52 / 1.44 | 0.86 / 1.41 / 1.47 | 6428 |
| 2000 | 1 | 55.79 / 55.79 / 55.79 | 0 | 0.36 / 1.83 / 55.33 | 0.36 / 1.80 | 1.08 / 1.83 / 1.95 | 5169 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.36 / 0.89 / 50.56 | 0.36 / 0.88 | 2.33 / 2.63 / 2.69 | 6471 |
| 250 | 4 | 83.98 / 86.95 / 86.95 | 0 | 0.42 / 1.10 / 55.59 | 0.42 / 1.07 | 1.27 / 1.80 / 1.83 | 6661 |
| 500 | 3 | 71.73 / 71.73 / 71.73 | 0 | 0.49 / 1.20 / 49.97 | 0.48 / 1.19 | 1.04 / 1.47 / 1.65 | 5162 |
| 1000 | 2 | 60.61 / 60.61 / 60.61 | 0 | 0.46 / 1.31 / 48.10 | 0.46 / 1.31 | 0.57 / 1.26 / 1.33 | 6241 |
| 2000 | 1 | 50.85 / 50.85 / 50.85 | 0 | 0.35 / 1.53 / 51.85 | 0.35 / 1.53 | 0.59 / 1.12 / 1.33 | 5241 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.82 / 1.87 / 11.28 | 0.76 / 1.40 | 1.86 / 4.00 / 4.84 | 6750 |
| 250 | 4 | 28.82 / 35.02 / 35.02 | 0 | 0.61 / 1.64 / 10.18 | 0.49 / 1.33 | 1.15 / 2.83 / 4.97 | 7167 |
| 500 | 3 | 42.23 / 42.23 / 42.23 | 0 | 0.54 / 1.57 / 9.99 | 0.47 / 1.47 | 0.73 / 1.58 / 1.82 | 5894 |
| 1000 | 2 | 14.65 / 14.65 / 14.65 | 0 | 0.78 / 3.03 / 10.99 | 0.64 / 1.72 | 3.21 / 8.12 / 12.81 | 8538 |
| 2000 | 1 | 12.91 / 12.91 / 12.91 | 0 | 0.78 / 2.03 / 15.39 | 0.72 / 1.94 | 1.12 / 2.36 / 2.66 | 4667 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.90 / 6.29 / 24.32 | 1.38 / 4.20 | 4.82 / 20.18 / 27.39 | 6782 |
| 250 | 4 | 70.65 / 75.70 / 75.70 | 0 | 1.59 / 2.81 / 14.94 | 1.15 / 1.97 | 2.18 / 2.33 / 3.14 | 7705 |
| 500 | 3 | 85.53 / 85.53 / 85.53 | 0 | 1.50 / 3.32 / 15.95 | 1.10 / 2.42 | 1.87 / 5.30 / 11.46 | 5602 |
| 1000 | 2 | 41.42 / 41.42 / 41.42 | 0 | 1.75 / 5.71 / 18.49 | 1.22 / 2.36 | 4.72 / 6.01 / 6.78 | 8680 |
| 2000 | 1 | 18.77 / 18.77 / 18.77 | 0 | 1.88 / 5.95 / 16.64 | 1.44 / 4.82 | 4.93 / 7.63 / 10.16 | 5732 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.94 | 486.1 | 162.0 | 25.6 / 32.6 | 228.5 / 278.5 | 14.8 / 16.0 | 42.6 / 59.7 | 52 / 76 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.08 | 472.7 | 157.6 | 29.7 / 33.1 | 230.0 / 278.8 | 16.8 / 18.8 | 42.2 / 59.7 | 93 / 126 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.65 | 425.0 | 141.7 | 35.8 / 43.7 | 228.3 / 286.7 | 19.8 / 22.8 | 39.3 / 68.8 | 196 / 230 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.67 | 277.0 | 92.3 | 18.2 / 25.4 | 239.9 / 336.4 | 9.4 / 10.0 | 36.4 / 59.3 | 52 / 81 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.30 | 289.2 | 96.4 | 21.2 / 26.3 | 238.6 / 336.6 | 10.2 / 10.8 | 37.6 / 59.7 | 94 / 121 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.29 | 289.6 | 96.5 | 25.9 / 31.4 | 228.7 / 345.2 | 11.8 / 12.5 | 37.3 / 79.4 | 191 / 238 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.56 | 525.9 | 175.3 | 24.7 / 30.0 | 183.3 / 229.3 | 13.7 / 15.0 | 40.2 / 59.8 | 52 / 78 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.46 | 538.6 | 179.5 | 29.1 / 36.1 | 195.2 / 248.6 | 15.7 / 17.9 | 42.0 / 59.7 | 97 / 131 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.89 | 490.6 | 163.5 | 35.8 / 43.2 | 198.4 / 238.5 | 19.1 / 22.1 | 40.6 / 59.6 | 188 / 226 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.76 | 273.9 | 91.3 | 18.0 / 24.6 | 220.1 / 269.0 | 8.6 / 9.2 | 26.5 / 39.9 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.24 | 291.2 | 97.1 | 21.5 / 25.6 | 232.2 / 278.3 | 9.4 / 10.0 | 28.1 / 49.8 | 99 / 136 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.50 | 282.4 | 94.1 | 25.8 / 31.4 | 228.8 / 288.7 | 11.0 / 11.7 | 27.4 / 59.7 | 172 / 230 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.80 | 307.8 | 102.6 | 17.0 / 24.4 | 239.8 / 323.6 | 7.5 / 7.9 | 31.2 / 49.8 | 51 / 79 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 7.84 | 306.3 | 102.1 | 19.4 / 25.0 | 239.1 / 352.7 | 8.2 / 8.7 | 31.1 / 69.4 | 96 / 138 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.44 | 284.4 | 94.8 | 23.3 / 27.7 | 221.7 / 343.8 | 9.6 / 10.5 | 29.6 / 69.5 | 166 / 219 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 22.15 | 108.4 | 36.1 | 19.3 / 22.8 | 73.4 / 280.3 | 10.6 / 11.7 | 11.4 / 77.9 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 16.07 | 149.4 | 49.8 | 25.1 / 30.2 | 102.7 / 305.3 | 12.4 / 13.9 | 11.8 / 109.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 16.96 | 141.5 | 47.2 | 34.7 / 42.3 | 100.9 / 293.4 | 17.1 / 18.7 | 11.8 / 78.0 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 22.35 | 107.4 | 35.8 | 20.2 / 23.9 | 58.9 / 249.1 | 11.0 / 12.2 | 10.3 / 109.0 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.13 | 132.4 | 44.1 | 27.5 / 32.4 | 74.3 / 248.9 | 14.7 / 16.0 | 11.8 / 108.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.36 | 138.3 | 46.1 | 40.3 / 49.9 | 86.5 / 279.4 | 21.9 / 23.4 | 13.6 / 108.7 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.68 | 312.3 | 104.1 | 17.8 / 21.0 | 136.1 / 198.1 | 8.3 / 8.7 | 23.2 / 32.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 5.46 | 439.7 | 146.6 | 21.8 / 25.8 | 174.8 / 214.4 | 10.1 / 10.7 | 27.7 / 40.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 5.87 | 409.0 | 136.3 | 28.7 / 34.6 | 171.0 / 239.0 | 13.2 / 14.0 | 26.6 / 49.4 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 11.72 | 204.7 | 68.2 | 14.9 / 16.9 | 188.5 / 338.7 | 7.3 / 8.1 | 35.5 / 73.0 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 11.07 | 216.9 | 72.3 | 17.8 / 21.3 | 206.0 / 322.7 | 8.6 / 9.2 | 37.9 / 59.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 11.81 | 203.3 | 67.8 | 24.0 / 30.7 | 205.1 / 354.6 | 10.6 / 11.4 | 38.3 / 59.8 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
