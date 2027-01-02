# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-02 (3d873e8).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 30.85 ms | 50.27 ms | 31.41 ms | 29.53 ms | 29.49 ms | 205.99 ms | 214.54 ms | 177.63 ms | 185.75 ms |
| Warm start (attaching to running server) | 10.03 ms | 9.32 ms | 10.89 ms | 8.93 ms | 8.58 ms | 84.98 ms | 86.03 ms | 53.16 ms | 30.37 ms |
| Total wall time (requests) | 42.3s (3850 req) | 78.6s (3850 req) | 34.8s (3850 req) | 95.7s (3850 req) | 90.6s (3850 req) | 428.3s (3850 req) | 404.1s (3850 req) | 63.2s (3850 req) | 86.2s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 18.90 ms / 0.19% | 46.44 ms / 0.46% | 13.01 ms / 0.13% | 64.18 ms / 0.64% | 56.29 ms / 0.56% | 38.45 ms / 0.38% | 43.66 ms / 0.44% | 14.45 ms / 0.14% | 30.50 ms / 0.31% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.86 ms / 3.36% | 10.41 ms / 4.18% | 5.61 ms / 2.48% | 7.41 ms / 3.09% | 11.81 ms / 5.92% | 12.54 ms / 3.42% | 14.01 ms / 3.88% | 6.77 ms / 2.84% | 14.07 ms / 5.77% |
| Server burst CPU (avg / peak) | 177.8% / 289.1% | 231.4% / 349.4% | 149.6% / 249.3% | 261.9% / 388.8% | 242.9% / 374.5% | 34.5% / 163.2% | 41.5% / 146.9% | 90.1% / 186.8% | 140.5% / 289.7% |
| Per-process TUI burst CPU (avg / peak) | 24.7% / 69.9% | 16.5% / 64.9% | 23.6% / 54.9% | 8.6% / 40.0% | 15.6% / 50.0% | 3.7% / 54.6% | 4.4% / 54.5% | 15.2% / 38.1% | 23.0% / 57.4% |
| Server RSS (avg / peak) | 42.7 / 84.4 MB | 25.9 / 57.3 MB | 39.6 / 75.9 MB | 26.1 / 60.3 MB | 26.0 / 58.7 MB | 26.4 / 41.5 MB | 25.1 / 40.2 MB | 27.0 / 33.8 MB | 34.9 / 44.4 MB |
| Per-process TUI RSS (avg / peak) | 11.3 / 17.7 MB | 7.7 / 13.4 MB | 9.7 / 16.9 MB | 7.0 / 12.8 MB | 6.7 / 12.1 MB | 5.4 / 15.0 MB | 5.5 / 14.8 MB | 10.7 / 19.9 MB | 9.7 / 18.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 9.03 ~ 17.13 ms | 9.45 ~ 22.28 ms | 7.09 ~ 13.66 ms | 6.58 ~ 16.14 ms | 8.21 ~ 19.59 ms | 74.94 ~ 125.09 ms | 73.56 ~ 134.28 ms | 13.61 ~ 33.52 ms | 19.57 ~ 73.53 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.68 ms | 0.80 ms | 0.44 ms | 0.67 ms | 1.12 ms | 0.52 ms | 0.72 ms | 0.69 ms | 2.25 ms |
| Isolated scroll p99 (real terminal writes) | 2.62 ms | 4.81 ms | 2.75 ms | 3.89 ms | 3.98 ms | 2.66 ms | 2.40 ms | 2.54 ms | 6.79 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 2.10 / 6.25 / 19.11 ms | 2.41 / 8.27 / 26.71 ms | 1.27 / 5.64 / 12.49 ms | 1.26 / 5.87 / 13.73 ms | 3.07 / 10.75 / 28.34 ms | 1.14 / 35.56 / 297.44 ms | 1.53 / 37.96 / 234.81 ms | 0.99 / 15.68 / 172.54 ms | 2.25 / 71.89 / 147.99 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.67 / 1.36 / 3.89 | 0.67 / 1.25 | 1.97 / 3.46 / 3.60 | 6700 |
| 250 | 4 | 17.13 / 19.17 / 19.17 | 0 | 0.76 / 1.58 / 2.87 | 0.75 / 1.42 | 1.71 / 2.34 / 2.37 | 8230 |
| 500 | 3 | 13.56 / 13.56 / 13.56 | 0 | 0.83 / 1.84 / 3.06 | 0.81 / 1.78 | 1.47 / 2.19 / 2.20 | 6731 |
| 1000 | 2 | 9.91 / 9.91 / 9.91 | 0 | 0.65 / 1.52 / 3.23 | 0.65 / 1.29 | 3.13 / 3.71 / 3.72 | 8615 |
| 2000 | 1 | 9.03 / 9.03 / 9.03 | 0 | 0.68 / 2.62 / 3.13 | 0.67 / 2.62 | 1.38 / 2.47 / 2.60 | 5718 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.88 / 2.71 / 8.52 | 0.85 / 2.71 | 5.49 / 9.31 / 9.43 | 6739 |
| 250 | 4 | 16.36 / 22.15 / 22.15 | 0 | 0.85 / 2.85 / 5.55 | 0.82 / 2.50 | 3.50 / 6.01 / 6.19 | 8223 |
| 500 | 3 | 22.28 / 22.28 / 22.28 | 0 | 0.95 / 3.28 / 4.98 | 0.92 / 3.05 | 1.61 / 4.96 / 5.91 | 6550 |
| 1000 | 2 | 11.97 / 11.97 / 11.97 | 0 | 0.86 / 2.44 / 9.13 | 0.83 / 2.15 | 7.61 / 9.60 / 11.39 | 9232 |
| 2000 | 1 | 9.45 / 9.45 / 9.45 | 0 | 0.80 / 4.81 / 6.98 | 0.79 / 4.81 | 0.61 / 4.91 / 4.95 | 5297 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.47 / 1.24 / 3.00 | 0.45 / 1.08 | 1.45 / 2.87 / 3.05 | 6854 |
| 250 | 4 | 9.40 / 18.07 / 18.07 | 0 | 0.46 / 1.23 / 1.71 | 0.44 / 0.88 | 1.20 / 1.64 / 3.44 | 8322 |
| 500 | 3 | 13.66 / 13.66 / 13.66 | 0 | 0.53 / 1.48 / 2.90 | 0.49 / 1.34 | 1.11 / 1.73 / 1.92 | 6552 |
| 1000 | 2 | 7.30 / 7.30 / 7.30 | 0 | 0.43 / 1.25 / 2.57 | 0.41 / 1.19 | 2.77 / 5.01 / 5.93 | 8899 |
| 2000 | 1 | 7.09 / 7.09 / 7.09 | 0 | 0.44 / 2.75 / 3.07 | 0.43 / 2.72 | 0.57 / 1.83 / 2.24 | 5586 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.64 / 2.00 / 7.24 | 0.57 / 1.95 | 4.70 / 5.66 / 7.17 | 6840 |
| 250 | 4 | 16.14 / 17.84 / 17.84 | 0 | 0.63 / 1.63 / 6.09 | 0.55 / 1.47 | 2.59 / 3.35 / 3.78 | 8515 |
| 500 | 3 | 12.41 / 12.41 / 12.41 | 0 | 0.72 / 2.56 / 4.46 | 0.64 / 2.31 | 2.31 / 5.63 / 6.43 | 6821 |
| 1000 | 2 | 9.22 / 9.22 / 9.22 | 0 | 0.64 / 2.53 / 5.22 | 0.57 / 2.45 | 2.98 / 5.78 / 5.94 | 6876 |
| 2000 | 1 | 6.58 / 6.58 / 6.58 | 0 | 0.67 / 3.89 / 4.97 | 0.58 / 3.89 | 1.07 / 2.91 / 3.22 | 5599 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.20 / 2.64 / 5.40 | 1.18 / 2.44 | 3.90 / 6.09 / 6.15 | 6973 |
| 250 | 4 | 19.59 / 21.97 / 21.97 | 0 | 1.18 / 3.03 / 5.16 | 1.16 / 2.97 | 2.48 / 3.95 / 4.37 | 7869 |
| 500 | 3 | 17.15 / 17.15 / 17.15 | 0 | 1.31 / 3.15 / 3.94 | 1.27 / 2.85 | 2.58 / 4.18 / 4.89 | 6778 |
| 1000 | 2 | 10.63 / 10.63 / 10.63 | 0 | 1.27 / 3.23 / 4.08 | 1.23 / 3.11 | 1.51 / 3.14 / 3.53 | 6922 |
| 2000 | 1 | 8.21 / 8.21 / 8.21 | 0 | 1.12 / 3.98 / 4.61 | 1.11 / 3.98 | 2.54 / 3.46 / 3.58 | 4955 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.65 / 1.49 / 66.84 | 0.64 / 1.46 | 1.56 / 4.79 / 5.70 | 6132 |
| 250 | 4 | 125.09 / 127.53 / 127.53 | 0 | 0.77 / 2.25 / 81.49 | 0.75 / 1.67 | 1.84 / 2.22 / 2.42 | 7419 |
| 500 | 3 | 102.53 / 102.53 / 102.53 | 0 | 0.78 / 1.92 / 72.12 | 0.76 / 1.80 | 1.84 / 2.96 / 3.41 | 5390 |
| 1000 | 2 | 94.08 / 94.08 / 94.08 | 0 | 0.70 / 1.88 / 68.72 | 0.70 / 1.84 | 2.09 / 3.41 / 3.47 | 6396 |
| 2000 | 1 | 74.94 / 74.94 / 74.94 | 0 | 0.52 / 2.66 / 62.72 | 0.51 / 2.66 | 1.29 / 2.21 / 2.22 | 5246 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 1.50 / 68.75 | 0.71 / 1.48 | 2.51 / 4.46 / 4.94 | 6068 |
| 250 | 4 | 134.28 / 136.29 / 136.29 | 0 | 0.87 / 1.86 / 71.74 | 0.86 / 1.73 | 2.13 / 3.24 / 3.45 | 6941 |
| 500 | 3 | 114.11 / 114.11 / 114.11 | 0 | 0.89 / 2.11 / 71.94 | 0.87 / 2.02 | 2.06 / 3.07 / 3.54 | 5441 |
| 1000 | 2 | 90.93 / 90.93 / 90.93 | 0 | 0.83 / 2.11 / 66.31 | 0.83 / 2.02 | 1.47 / 2.99 / 3.81 | 6691 |
| 2000 | 1 | 73.56 / 73.56 / 73.56 | 0 | 0.72 / 2.40 / 65.31 | 0.72 / 2.34 | 1.70 / 3.05 / 3.48 | 5026 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.76 / 2.20 / 20.97 | 0.61 / 1.72 | 2.05 / 4.86 / 5.70 | 6487 |
| 250 | 4 | 33.52 / 35.23 / 35.23 | 0 | 0.77 / 1.67 / 15.18 | 0.68 / 1.42 | 1.38 / 3.49 / 4.38 | 7875 |
| 500 | 3 | 24.33 / 24.33 / 24.33 | 0 | 0.78 / 2.09 / 10.90 | 0.69 / 1.90 | 0.75 / 1.69 / 3.26 | 5635 |
| 1000 | 2 | 13.61 / 13.61 / 13.61 | 0 | 0.78 / 2.32 / 8.52 | 0.71 / 1.99 | 2.91 / 4.99 / 6.21 | 8532 |
| 2000 | 1 | 14.88 / 14.88 / 14.88 | 0 | 0.69 / 2.54 / 9.07 | 0.63 / 2.40 | 0.81 / 1.50 / 1.57 | 5996 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.66 / 5.50 / 21.68 | 1.23 / 2.77 | 3.33 / 4.80 / 5.28 | 6627 |
| 250 | 4 | 73.53 / 82.83 / 82.83 | 0 | 1.62 / 3.40 / 19.27 | 1.11 / 1.80 | 2.40 / 3.67 / 3.90 | 8432 |
| 500 | 3 | 53.53 / 53.53 / 53.53 | 0 | 1.50 / 4.13 / 15.82 | 1.06 / 2.15 | 3.25 / 4.94 / 5.28 | 6128 |
| 1000 | 2 | 36.03 / 36.03 / 36.03 | 0 | 1.84 / 5.49 / 20.39 | 1.28 / 2.71 | 4.84 / 28.55 / 40.40 | 8395 |
| 2000 | 1 | 19.57 / 19.57 / 19.57 | 0 | 2.25 / 6.79 / 19.01 | 1.19 / 3.95 | 0.20 / 0.22 / 0.30 | 5759 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.83 | 497.2 | 165.7 | 26.1 / 33.6 | 228.2 / 278.4 | 14.6 / 15.9 | 43.5 / 59.7 | 52 / 78 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.99 | 480.7 | 160.2 | 30.0 / 35.7 | 230.2 / 277.9 | 16.8 / 19.1 | 43.1 / 68.9 | 99 / 127 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.51 | 435.9 | 145.3 | 35.8 / 41.4 | 230.9 / 285.7 | 19.9 / 23.2 | 40.5 / 69.5 | 171 / 217 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.77 | 273.6 | 91.2 | 18.6 / 26.9 | 232.1 / 318.7 | 9.2 / 9.6 | 34.0 / 59.8 | 52 / 76 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 7.90 | 303.9 | 101.3 | 21.6 / 27.8 | 240.9 / 317.0 | 10.0 / 10.5 | 37.4 / 69.6 | 94 / 130 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 7.94 | 302.4 | 100.8 | 26.0 / 32.9 | 235.0 / 334.6 | 11.6 / 12.3 | 37.1 / 69.5 | 182 / 218 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.58 | 430.3 | 143.4 | 24.6 / 31.1 | 156.3 / 186.5 | 13.6 / 14.8 | 33.6 / 49.8 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.31 | 452.4 | 150.8 | 29.0 / 37.2 | 172.1 / 218.6 | 15.7 / 17.6 | 37.0 / 49.8 | 96 / 127 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.37 | 447.3 | 149.1 | 36.4 / 43.5 | 185.7 / 228.7 | 19.2 / 22.1 | 38.5 / 69.6 | 194 / 226 | 133 / 204 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.51 | 282.0 | 94.0 | 17.8 / 26.2 | 226.5 / 298.7 | 8.7 / 9.1 | 28.5 / 39.9 | 52 / 75 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.21 | 292.3 | 97.4 | 20.9 / 26.7 | 230.4 / 288.2 | 9.5 / 10.0 | 29.8 / 49.7 | 96 / 138 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.46 | 283.8 | 94.6 | 25.6 / 31.3 | 217.9 / 307.5 | 11.2 / 11.9 | 29.0 / 69.6 | 171 / 218 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.11 | 295.8 | 98.6 | 17.5 / 26.5 | 209.1 / 268.5 | 7.4 / 7.7 | 25.9 / 39.9 | 52 / 79 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 7.87 | 305.0 | 101.7 | 20.5 / 26.9 | 224.2 / 279.1 | 8.1 / 8.6 | 26.7 / 49.7 | 99 / 140 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.27 | 290.3 | 96.8 | 25.1 / 30.2 | 220.7 / 307.7 | 9.5 / 10.2 | 25.7 / 49.7 | 179 / 227 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 26.44 | 90.8 | 30.3 | 19.2 / 22.2 | 82.4 / 326.7 | 10.6 / 11.4 | 9.5 / 109.2 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 23.75 | 101.1 | 33.7 | 24.9 / 29.5 | 95.3 / 383.6 | 13.0 / 14.3 | 9.7 / 108.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 20.20 | 118.8 | 39.6 | 34.8 / 43.0 | 117.2 / 382.9 | 17.0 / 18.3 | 14.4 / 93.1 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 23.91 | 100.4 | 33.5 | 19.4 / 23.7 | 103.8 / 326.4 | 10.9 / 12.0 | 15.7 / 109.2 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 22.23 | 108.0 | 36.0 | 26.9 / 32.3 | 119.6 / 383.7 | 14.4 / 15.8 | 18.4 / 109.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 22.82 | 105.2 | 35.1 | 38.9 / 50.2 | 121.6 / 369.5 | 21.6 / 23.5 | 19.0 / 109.2 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.14 | 336.1 | 112.0 | 17.5 / 20.6 | 140.3 / 230.9 | 8.6 / 9.4 | 23.0 / 32.5 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 5.77 | 415.9 | 138.6 | 21.7 / 26.0 | 169.0 / 253.7 | 9.9 / 10.8 | 26.7 / 37.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.81 | 499.1 | 166.4 | 26.8 / 32.1 | 186.6 / 263.1 | 12.5 / 13.7 | 28.0 / 39.9 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 10.85 | 221.2 | 73.7 | 15.2 / 18.4 | 195.3 / 350.9 | 7.0 / 7.4 | 35.0 / 57.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 10.89 | 220.3 | 73.4 | 17.7 / 20.4 | 208.2 / 321.2 | 8.8 / 9.9 | 37.9 / 70.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 10.82 | 221.9 | 74.0 | 24.0 / 28.5 | 207.1 / 319.6 | 10.5 / 11.6 | 37.5 / 59.4 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
