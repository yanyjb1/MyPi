# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-02 (8f0160a).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, FreeBSD x86_64, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe`; use per-request CPU cost and memory to compare MyPi's own overhead. Memory figures use native OS counters (RSS on Linux, PrivateUsage on Windows, phys_footprint on macOS) and are best compared within the same platform.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 29.81 ms | 50.57 ms | 30.67 ms | 29.84 ms | 28.54 ms | 169.69 ms | 219.75 ms | 259.24 ms | 170.86 ms |
| Warm start (attaching to running server) | 9.24 ms | 9.38 ms | 9.93 ms | 9.17 ms | 7.94 ms | 82.90 ms | 89.66 ms | 47.68 ms | 63.17 ms |
| Total wall time (requests) | 40.1s (3850 req) | 76.6s (3850 req) | 33.8s (3850 req) | 87.5s (3850 req) | 54.7s (3850 req) | 420.2s (3850 req) | 413.3s (3850 req) | 62.3s (3850 req) | 91.9s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 17.56 ms / 0.18% | 43.92 ms / 0.44% | 12.54 ms / 0.13% | 57.04 ms / 0.57% | 31.61 ms / 0.32% | 39.28 ms / 0.39% | 44.53 ms / 0.45% | 13.83 ms / 0.14% | 32.83 ms / 0.33% |
| TUI CPU cost (ms/req / steady-60fps core share) | 6.90 ms / 2.92% | 10.42 ms / 3.94% | 5.54 ms / 2.39% | 7.23 ms / 2.84% | 6.99 ms / 3.17% | 12.46 ms / 3.28% | 13.67 ms / 3.71% | 6.36 ms / 2.61% | 14.99 ms / 6.04% |
| Server burst CPU (avg / peak) | 174.7% / 282.0% | 224.7% / 364.4% | 148.6% / 249.7% | 254.9% / 374.4% | 228.1% / 344.0% | 35.9% / 143.1% | 41.4% / 157.5% | 88.2% / 181.5% | 142.1% / 264.5% |
| Per-process TUI burst CPU (avg / peak) | 24.6% / 69.9% | 18.1% / 59.9% | 24.3% / 64.9% | 9.5% / 44.9% | 16.0% / 54.9% | 3.8% / 54.6% | 4.3% / 62.5% | 14.3% / 36.3% | 22.2% / 64.7% |
| Server RSS (avg / peak) | 42.4 / 74.5 MB | 25.9 / 58.1 MB | 39.4 / 76.5 MB | 27.6 / 58.8 MB | 23.8 / 55.0 MB | 25.6 / 41.1 MB | 23.8 / 40.2 MB | 27.8 / 33.0 MB | 35.4 / 49.0 MB |
| Per-process TUI RSS (avg / peak) | 11.3 / 18.8 MB | 7.7 / 13.6 MB | 9.7 / 17.4 MB | 6.9 / 13.2 MB | 6.7 / 12.1 MB | 5.5 / 15.3 MB | 5.5 / 14.3 MB | 10.1 / 16.6 MB | 9.2 / 20.2 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 1.25% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 1.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 6.30 ~ 22.74 ms | 8.82 ~ 20.51 ms | 7.89 ~ 15.71 ms | 7.42 ~ 13.88 ms | 6.57 ~ 20.63 ms | 76.20 ~ 123.74 ms | 78.57 ~ 130.98 ms | 10.69 ~ 44.03 ms | 24.07 ~ 54.61 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.62 ms | 0.78 ms | 0.43 ms | 0.54 ms | 0.64 ms | 0.48 ms | 0.58 ms | 0.63 ms | 1.69 ms |
| Isolated scroll p99 (real terminal writes) | 2.56 ms | 4.22 ms | 2.70 ms | 3.62 ms | 2.63 ms | 2.26 ms | 2.41 ms | 2.11 ms | 5.57 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.50 / 6.13 / 11.68 ms | 1.97 / 7.79 / 37.37 ms | 1.02 / 4.92 / 9.94 ms | 0.98 / 4.93 / 17.38 ms | 1.39 / 5.69 / 14.61 ms | 1.41 / 36.34 / 275.44 ms | 1.55 / 42.87 / 213.55 ms | 1.06 / 17.50 / 140.32 ms | 2.52 / 122.28 / 252.29 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.59 / 1.37 / 3.26 | 0.58 / 1.21 | 1.60 / 3.53 / 3.62 | 6721 |
| 250 | 4 | 15.17 / 15.44 / 15.44 | 0 | 0.61 / 1.52 / 2.91 | 0.59 / 1.39 | 1.35 / 2.00 / 2.21 | 8119 |
| 500 | 3 | 22.74 / 22.74 / 22.74 | 0 | 0.67 / 1.62 / 2.64 | 0.65 / 1.55 | 1.75 / 2.82 / 2.92 | 6073 |
| 1000 | 2 | 12.13 / 12.13 / 12.13 | 0 | 0.58 / 1.26 / 3.08 | 0.57 / 1.19 | 2.79 / 3.24 / 3.40 | 8641 |
| 2000 | 1 | 6.30 / 6.30 / 6.30 | 0 | 0.62 / 2.56 / 3.36 | 0.60 / 2.57 | 1.72 / 2.74 / 2.92 | 5744 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.82 / 2.83 / 8.24 | 0.80 / 2.65 | 4.63 / 7.83 / 8.04 | 6647 |
| 250 | 4 | 18.95 / 19.52 / 19.52 | 0 | 0.83 / 3.17 / 5.87 | 0.80 / 3.13 | 3.11 / 5.16 / 6.00 | 8496 |
| 500 | 3 | 20.51 / 20.51 / 20.51 | 0 | 0.85 / 3.03 / 5.43 | 0.82 / 2.83 | 3.08 / 6.16 / 6.86 | 6103 |
| 1000 | 2 | 12.18 / 12.18 / 12.18 | 0 | 0.80 / 2.05 / 10.22 | 0.78 / 1.92 | 7.64 / 10.34 / 10.41 | 8819 |
| 2000 | 1 | 8.82 / 8.82 / 8.82 | 0 | 0.78 / 4.22 / 6.53 | 0.77 / 4.22 | 1.13 / 4.49 / 5.50 | 5254 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 1.15 / 2.78 | 0.43 / 1.08 | 2.18 / 2.55 / 2.59 | 6827 |
| 250 | 4 | 9.66 / 12.52 / 12.52 | 0 | 0.46 / 1.33 / 1.77 | 0.44 / 1.23 | 1.24 / 1.92 / 3.01 | 8188 |
| 500 | 3 | 15.71 / 15.71 / 15.71 | 0 | 0.53 / 1.29 / 2.55 | 0.47 / 1.20 | 1.24 / 1.77 / 1.81 | 6382 |
| 1000 | 2 | 8.54 / 8.54 / 8.54 | 0 | 0.41 / 1.33 / 2.50 | 0.40 / 1.24 | 2.19 / 2.87 / 3.63 | 9109 |
| 2000 | 1 | 7.89 / 7.89 / 7.89 | 0 | 0.43 / 2.70 / 3.11 | 0.42 / 2.70 | 0.72 / 2.26 / 2.56 | 5077 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.58 / 2.03 / 5.78 | 0.52 / 1.92 | 3.45 / 5.67 / 5.91 | 7015 |
| 250 | 4 | 13.41 / 16.61 / 16.61 | 0 | 0.54 / 1.62 / 3.73 | 0.49 / 1.57 | 2.14 / 2.56 / 2.66 | 7973 |
| 500 | 3 | 13.88 / 13.88 / 13.88 | 0 | 0.61 / 2.49 / 4.22 | 0.53 / 2.26 | 2.80 / 4.36 / 5.53 | 5930 |
| 1000 | 2 | 11.48 / 11.48 / 11.48 | 0 | 0.58 / 2.55 / 4.69 | 0.53 / 2.47 | 1.15 / 3.03 / 3.04 | 7115 |
| 2000 | 1 | 7.42 / 7.42 / 7.42 | 0 | 0.54 / 3.62 / 4.99 | 0.50 / 3.62 | 2.30 / 5.31 / 5.56 | 5721 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.66 / 1.61 / 3.72 | 0.65 / 1.50 | 2.75 / 4.14 / 4.31 | 6638 |
| 250 | 4 | 20.63 / 22.64 / 22.64 | 0 | 0.68 / 1.47 / 3.09 | 0.67 / 1.34 | 1.66 / 2.44 / 2.67 | 8362 |
| 500 | 3 | 12.82 / 12.82 / 12.82 | 0 | 0.71 / 1.81 / 3.22 | 0.69 / 1.64 | 0.91 / 1.60 / 2.57 | 6434 |
| 1000 | 2 | 7.38 / 7.38 / 7.38 | 0 | 0.61 / 1.35 / 3.26 | 0.60 / 1.26 | 3.00 / 3.81 / 3.90 | 8457 |
| 2000 | 1 | 6.57 / 6.57 / 6.57 | 0 | 0.64 / 2.63 / 3.35 | 0.63 / 2.63 | 0.89 / 1.74 / 2.21 | 5601 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.66 / 1.42 / 64.92 | 0.66 / 1.38 | 2.16 / 3.88 / 3.98 | 6082 |
| 250 | 4 | 123.74 / 138.21 / 138.21 | 0 | 0.71 / 1.73 / 72.07 | 0.71 / 1.60 | 1.96 / 2.42 / 2.65 | 6897 |
| 500 | 3 | 108.38 / 108.38 / 108.38 | 0 | 0.80 / 2.56 / 78.54 | 0.76 / 2.08 | 2.03 / 3.48 / 3.88 | 5208 |
| 1000 | 2 | 95.76 / 95.76 / 95.76 | 0 | 0.69 / 2.11 / 66.15 | 0.69 / 2.04 | 1.70 / 2.46 / 2.93 | 6166 |
| 2000 | 1 | 76.20 / 76.20 / 76.20 | 0 | 0.48 / 2.26 / 64.48 | 0.48 / 2.28 | 1.35 / 2.11 / 2.12 | 5207 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.73 / 1.57 / 70.87 | 0.72 / 1.54 | 3.44 / 6.00 / 6.71 | 5605 |
| 250 | 4 | 130.98 / 132.18 / 132.18 | 0 | 0.80 / 1.95 / 74.90 | 0.80 / 1.87 | 2.13 / 2.58 / 2.85 | 6922 |
| 500 | 3 | 113.45 / 113.45 / 113.45 | 0 | 0.85 / 2.19 / 75.06 | 0.84 / 2.10 | 2.04 / 2.99 / 3.43 | 5511 |
| 1000 | 2 | 95.68 / 95.68 / 95.68 | 0 | 0.81 / 2.28 / 73.51 | 0.81 / 2.12 | 1.75 / 3.45 / 3.45 | 6239 |
| 2000 | 1 | 78.57 / 78.57 / 78.57 | 0 | 0.58 / 2.41 / 68.62 | 0.57 / 2.42 | 1.14 / 1.87 / 2.10 | 5263 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.66 / 2.42 / 23.50 | 0.47 / 1.27 | 1.73 / 5.04 / 6.36 | 6728 |
| 250 | 4 | 39.68 / 41.88 / 41.88 | 0 | 0.73 / 1.93 / 13.22 | 0.64 / 1.47 | 1.10 / 3.31 / 4.73 | 7954 |
| 500 | 3 | 44.03 / 44.03 / 44.03 | 0 | 0.77 / 2.25 / 8.22 | 0.70 / 2.00 | 1.12 / 2.50 / 2.71 | 5816 |
| 1000 | 2 | 25.22 / 25.22 / 25.22 | 0 | 0.75 / 2.15 / 9.80 | 0.65 / 1.64 | 2.70 / 5.59 / 6.71 | 8435 |
| 2000 | 1 | 10.69 / 10.69 / 10.69 | 0 | 0.63 / 2.11 / 6.56 | 0.58 / 1.89 | 1.51 / 3.81 / 5.41 | 5784 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.65 / 6.42 / 24.52 | 1.23 / 2.50 | 4.90 / 7.10 / 7.97 | 7127 |
| 250 | 4 | 50.47 / 57.41 / 57.41 | 0 | 1.60 / 3.80 / 17.84 | 1.18 / 2.24 | 3.48 / 5.83 / 6.32 | 7804 |
| 500 | 3 | 54.61 / 54.61 / 54.61 | 0 | 1.69 / 4.34 / 16.98 | 1.23 / 2.65 | 3.80 / 7.98 / 13.47 | 5646 |
| 1000 | 2 | 31.47 / 31.47 / 31.47 | 0 | 1.73 / 5.33 / 16.96 | 1.24 / 2.28 | 4.76 / 5.97 / 6.71 | 8591 |
| 2000 | 1 | 24.07 / 24.07 / 24.07 | 0 | 1.69 / 5.57 / 13.41 | 1.20 / 3.81 | 2.43 / 6.39 / 6.72 | 5734 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.48 | 438.2 | 146.1 | 25.7 / 33.5 | 168.3 / 209.5 | 14.5 / 15.6 | 35.4 / 59.7 | 52 / 81 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.12 | 469.2 | 156.4 | 30.3 / 35.1 | 183.6 / 239.4 | 17.0 / 19.0 | 38.6 / 69.5 | 97 / 134 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.12 | 468.9 | 156.3 | 38.3 / 45.0 | 199.6 / 238.6 | 19.5 / 22.5 | 38.4 / 69.6 | 195 / 233 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.47 | 283.3 | 94.4 | 18.5 / 26.8 | 236.3 / 326.5 | 9.3 / 9.7 | 35.9 / 59.7 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.36 | 287.1 | 95.7 | 21.3 / 27.6 | 233.7 / 327.1 | 10.1 / 10.7 | 36.4 / 59.7 | 98 / 130 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.08 | 297.0 | 99.0 | 26.1 / 31.2 | 236.6 / 335.0 | 11.6 / 12.3 | 37.6 / 79.2 | 185 / 219 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.31 | 451.9 | 150.6 | 24.5 / 31.3 | 162.3 / 197.3 | 13.7 / 15.0 | 35.0 / 49.8 | 52 / 78 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.01 | 479.3 | 159.8 | 28.8 / 34.5 | 177.4 / 219.1 | 15.7 / 17.7 | 38.4 / 59.7 | 98 / 129 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.95 | 485.1 | 161.7 | 36.2 / 45.8 | 193.0 / 238.6 | 19.0 / 22.0 | 40.3 / 69.6 | 188 / 241 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.77 | 273.5 | 91.2 | 17.8 / 26.1 | 213.7 / 279.2 | 8.6 / 9.0 | 27.1 / 39.9 | 52 / 81 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.31 | 288.8 | 96.3 | 21.3 / 27.1 | 226.5 / 268.5 | 9.4 / 10.0 | 28.6 / 39.8 | 98 / 133 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.47 | 283.4 | 94.5 | 26.3 / 32.7 | 227.1 / 308.3 | 11.1 / 11.9 | 28.8 / 69.0 | 192 / 223 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.48 | 437.8 | 145.9 | 17.3 / 26.2 | 210.1 / 258.8 | 7.4 / 7.7 | 25.6 / 49.8 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.10 | 470.5 | 156.8 | 20.5 / 27.4 | 223.4 / 258.9 | 8.1 / 8.6 | 27.3 / 39.9 | 100 / 145 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.48 | 438.2 | 146.1 | 24.3 / 29.5 | 222.5 / 275.0 | 9.5 / 10.2 | 27.3 / 49.6 | 178 / 231 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 20.71 | 115.9 | 38.6 | 18.6 / 21.6 | 109.9 / 387.6 | 10.2 / 11.4 | 12.5 / 93.2 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 17.52 | 137.0 | 45.7 | 24.5 / 29.7 | 128.9 / 347.3 | 12.5 / 13.8 | 15.2 / 108.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.92 | 133.9 | 44.6 | 34.6 / 42.6 | 134.7 / 367.0 | 16.8 / 18.2 | 17.0 / 108.7 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 22.91 | 104.8 | 34.9 | 19.3 / 23.0 | 112.5 / 536.7 | 10.6 / 11.9 | 17.2 / 109.2 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 20.54 | 116.8 | 38.9 | 26.7 / 32.7 | 127.3 / 495.4 | 14.5 / 16.0 | 19.9 / 109.2 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 19.56 | 122.7 | 40.9 | 39.0 / 48.4 | 140.5 / 573.3 | 21.7 / 23.7 | 21.3 / 108.9 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.40 | 324.2 | 108.1 | 17.5 / 20.1 | 130.5 / 167.1 | 8.9 / 9.5 | 21.1 / 26.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 5.90 | 406.9 | 135.6 | 21.3 / 26.7 | 150.5 / 246.3 | 9.8 / 10.5 | 22.9 / 36.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.98 | 481.5 | 160.5 | 27.3 / 33.4 | 180.5 / 220.6 | 12.0 / 13.3 | 28.4 / 40.4 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 11.75 | 204.2 | 68.1 | 15.5 / 17.8 | 187.7 / 301.5 | 7.5 / 8.1 | 34.2 / 66.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 11.37 | 211.0 | 70.3 | 17.9 / 20.9 | 205.5 / 274.5 | 8.8 / 9.6 | 37.9 / 68.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 12.21 | 196.5 | 65.5 | 23.9 / 29.1 | 200.7 / 339.4 | 10.6 / 11.5 | 36.5 / 65.4 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
