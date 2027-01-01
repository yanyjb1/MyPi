# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-01 (3abc911).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 30.11 ms | 50.83 ms | 30.65 ms | 27.86 ms | 30.10 ms | 187.64 ms | 180.02 ms | 107.56 ms | 285.81 ms |
| Warm start (attaching to running server) | 9.49 ms | 9.67 ms | 10.39 ms | 7.28 ms | 8.49 ms | 84.31 ms | 74.84 ms | 37.77 ms | 31.57 ms |
| Total wall time (requests) | 41.1s (3850 req) | 107.3s (3850 req) | 37.8s (3850 req) | 87.3s (3850 req) | 73.6s (3850 req) | 439.7s (3850 req) | 269.1s (3850 req) | 46.3s (3850 req) | 106.3s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 21.09 ms / 0.21% | 74.75 ms / 0.75% | 16.95 ms / 0.17% | 63.76 ms / 0.64% | 46.58 ms / 0.47% | 47.87 ms / 0.48% | 30.88 ms / 0.31% | 13.20 ms / 0.13% | 45.52 ms / 0.46% |
| TUI CPU cost (ms/req / steady-60fps core share) | 6.29 ms / 2.50% | 11.16 ms / 4.04% | 5.64 ms / 2.46% | 5.41 ms / 2.24% | 9.21 ms / 3.93% | 13.07 ms / 3.35% | 8.09 ms / 2.09% | 4.68 ms / 1.97% | 16.08 ms / 6.69% |
| Server burst CPU (avg / peak) | 204.4% / 283.9% | 271.6% / 369.4% | 178.9% / 268.4% | 285.8% / 389.1% | 248.3% / 347.2% | 42.2% / 155.6% | 44.3% / 140.1% | 113.0% / 190.5% | 170.6% / 289.2% |
| Per-process TUI burst CPU (avg / peak) | 21.0% / 50.0% | 12.7% / 49.9% | 21.5% / 50.0% | 6.7% / 30.0% | 16.4% / 54.9% | 3.7% / 46.9% | 4.0% / 46.9% | 14.5% / 33.2% | 20.4% / 83.3% |
| Server RSS (avg / peak) | 46.1 / 84.8 MB | 27.7 / 63.5 MB | 42.7 / 80.9 MB | 26.3 / 61.9 MB | 26.0 / 60.7 MB | 36.0 / 54.4 MB | 31.2 / 51.3 MB | 23.8 / 32.7 MB | 36.7 / 49.7 MB |
| Per-process TUI RSS (avg / peak) | 11.4 / 17.7 MB | 7.8 / 13.8 MB | 9.6 / 16.0 MB | 6.6 / 13.3 MB | 6.8 / 11.7 MB | 14.2 / 21.9 MB | 14.3 / 21.7 MB | 10.3 / 16.6 MB | 11.2 / 58.2 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.12% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 6.59 ~ 17.49 ms | 10.49 ~ 27.70 ms | 6.99 ~ 13.63 ms | 5.09 ~ 15.18 ms | 8.72 ~ 23.64 ms | 72.06 ~ 126.17 ms | 57.97 ~ 78.50 ms | 9.62 ~ 22.21 ms | 27.25 ~ 115.69 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.64 ms | 0.83 ms | 0.44 ms | 0.43 ms | 0.80 ms | 0.60 ms | 0.47 ms | 0.41 ms | 2.11 ms |
| Isolated scroll p99 (real terminal writes) | 1.90 ms | 4.09 ms | 2.56 ms | 2.72 ms | 3.26 ms | 2.11 ms | 2.10 ms | 1.58 ms | 7.97 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.42 / 5.54 / 15.96 ms | 2.49 / 10.23 / 29.30 ms | 1.12 / 5.20 / 11.36 ms | 0.76 / 4.47 / 16.45 ms | 2.12 / 8.54 / 17.62 ms | 1.17 / 37.78 / 155.90 ms | 1.27 / 43.35 / 548.61 ms | 1.10 / 25.56 / 277.93 ms | 3.37 / 127.57 / 430.13 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.50 / 1.04 / 3.01 | 0.49 / 0.93 | 2.06 / 2.59 / 2.89 | 7187 |
| 250 | 4 | 17.49 / 27.42 / 27.42 | 0 | 0.55 / 1.19 / 1.57 | 0.54 / 0.90 | 1.32 / 1.86 / 1.94 | 8066 |
| 500 | 3 | 15.26 / 15.26 / 15.26 | 0 | 0.59 / 1.32 / 1.95 | 0.57 / 1.24 | 1.08 / 1.51 / 2.90 | 6434 |
| 1000 | 2 | 10.35 / 10.35 / 10.35 | 0 | 0.49 / 1.06 / 2.85 | 0.49 / 0.91 | 2.07 / 2.29 / 2.36 | 8594 |
| 2000 | 1 | 6.59 / 6.59 / 6.59 | 0 | 0.64 / 1.90 / 2.41 | 0.57 / 1.91 | 0.89 / 1.95 / 2.05 | 6334 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.82 / 2.63 / 8.28 | 0.81 / 2.54 | 5.29 / 8.92 / 9.56 | 6351 |
| 250 | 4 | 23.42 / 28.20 / 28.20 | 0 | 0.82 / 2.19 / 4.95 | 0.80 / 2.13 | 3.51 / 3.74 / 4.83 | 8043 |
| 500 | 3 | 27.70 / 27.70 / 27.70 | 0 | 0.94 / 3.47 / 7.03 | 0.90 / 3.32 | 3.55 / 5.55 / 6.46 | 6245 |
| 1000 | 2 | 14.70 / 14.70 / 14.70 | 0 | 0.90 / 2.85 / 4.87 | 0.87 / 2.81 | 1.29 / 2.47 / 2.56 | 6964 |
| 2000 | 1 | 10.49 / 10.49 / 10.49 | 0 | 0.83 / 4.09 / 6.51 | 0.81 / 3.95 | 1.69 / 2.85 / 3.00 | 5034 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.46 / 1.20 / 2.58 | 0.45 / 1.11 | 2.11 / 2.60 / 2.65 | 6548 |
| 250 | 4 | 9.86 / 13.23 / 13.23 | 0 | 0.48 / 1.24 / 2.06 | 0.45 / 1.06 | 1.21 / 1.52 / 2.53 | 8451 |
| 500 | 3 | 13.63 / 13.63 / 13.63 | 0 | 0.51 / 1.29 / 2.35 | 0.47 / 1.15 | 1.02 / 1.50 / 1.56 | 6563 |
| 1000 | 2 | 10.86 / 10.86 / 10.86 | 0 | 0.43 / 1.67 / 3.08 | 0.42 / 1.60 | 2.22 / 2.76 / 2.82 | 8869 |
| 2000 | 1 | 6.99 / 6.99 / 6.99 | 0 | 0.44 / 2.56 / 3.02 | 0.43 / 2.57 | 1.21 / 2.52 / 2.59 | 5780 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.47 / 1.67 / 4.67 | 0.42 / 1.56 | 3.11 / 4.65 / 4.89 | 6759 |
| 250 | 4 | 15.18 / 16.27 / 16.27 | 0 | 0.46 / 1.31 / 3.22 | 0.41 / 1.18 | 1.93 / 2.03 / 2.12 | 8365 |
| 500 | 3 | 13.14 / 13.14 / 13.14 | 0 | 0.54 / 2.46 / 4.02 | 0.48 / 2.23 | 1.51 / 2.47 / 2.83 | 6385 |
| 1000 | 2 | 7.54 / 7.54 / 7.54 | 0 | 0.50 / 2.16 / 4.48 | 0.44 / 2.00 | 2.28 / 6.15 / 6.30 | 6676 |
| 2000 | 1 | 5.09 / 5.09 / 5.09 | 0 | 0.43 / 2.72 / 3.32 | 0.38 / 2.63 | 1.58 / 2.04 / 2.06 | 5130 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.81 / 1.79 / 5.10 | 0.80 / 1.78 | 2.96 / 5.29 / 5.32 | 6762 |
| 250 | 4 | 23.64 / 24.30 / 24.30 | 0 | 0.84 / 2.12 / 4.75 | 0.82 / 1.99 | 1.85 / 3.35 / 3.87 | 8172 |
| 500 | 3 | 18.28 / 18.28 / 18.28 | 0 | 0.92 / 2.27 / 3.81 | 0.88 / 2.10 | 1.39 / 2.59 / 3.36 | 6248 |
| 1000 | 2 | 12.92 / 12.92 / 12.92 | 0 | 0.83 / 2.41 / 4.42 | 0.81 / 2.35 | 2.01 / 3.90 / 4.14 | 6374 |
| 2000 | 1 | 8.72 / 8.72 / 8.72 | 0 | 0.80 / 3.26 / 3.92 | 0.79 / 3.26 | 0.81 / 1.39 / 2.62 | 5740 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.68 / 1.52 / 67.75 | 0.00 / 15.62 | 2.07 / 4.90 / 5.54 | 5964 |
| 250 | 4 | 123.45 / 138.49 / 138.49 | 0 | 0.73 / 2.22 / 81.42 | 0.00 / 15.62 | 1.98 / 3.15 / 3.63 | 6859 |
| 500 | 3 | 126.17 / 126.17 / 126.17 | 0 | 0.84 / 3.11 / 80.11 | 0.00 / 15.62 | 1.74 / 4.39 / 4.92 | 5032 |
| 1000 | 2 | 121.31 / 121.31 / 121.31 | 0 | 0.70 / 1.95 / 67.18 | 0.00 / 15.62 | 1.12 / 2.43 / 2.65 | 6306 |
| 2000 | 1 | 72.06 / 72.06 / 72.06 | 0 | 0.60 / 2.11 / 63.65 | 0.00 / 15.62 | 1.19 / 1.93 / 3.29 | 5221 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.35 / 0.90 / 52.78 | 0.00 / 15.62 | 1.21 / 3.53 / 4.03 | 6534 |
| 250 | 4 | 77.81 / 80.79 / 80.79 | 0 | 0.46 / 1.14 / 53.38 | 0.00 / 15.62 | 1.14 / 1.34 / 1.47 | 7011 |
| 500 | 3 | 78.50 / 78.50 / 78.50 | 0 | 0.47 / 1.21 / 49.73 | 0.00 / 15.62 | 1.06 / 1.36 / 1.63 | 5691 |
| 1000 | 2 | 64.71 / 64.71 / 64.71 | 0 | 0.46 / 1.41 / 54.11 | 0.00 / 15.62 | 0.94 / 1.93 / 1.96 | 6335 |
| 2000 | 1 | 57.97 / 57.97 / 57.97 | 0 | 0.47 / 2.10 / 54.74 | 0.00 / 15.62 | 1.22 / 2.20 / 2.21 | 5227 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.40 / 0.91 / 6.78 | 0.35 / 0.82 | 1.70 / 2.11 / 3.54 | 6998 |
| 250 | 4 | 22.21 / 22.50 / 22.50 | 0 | 0.43 / 1.02 / 6.99 | 0.37 / 0.80 | 0.91 / 1.18 / 1.26 | 8110 |
| 500 | 3 | 22.11 / 22.11 / 22.11 | 0 | 0.41 / 1.32 / 6.80 | 0.36 / 0.93 | 1.01 / 1.22 / 1.32 | 6339 |
| 1000 | 2 | 10.22 / 10.22 / 10.22 | 0 | 0.43 / 1.20 / 7.22 | 0.36 / 0.93 | 1.81 / 1.90 / 1.92 | 9348 |
| 2000 | 1 | 9.62 / 9.62 / 9.62 | 0 | 0.41 / 1.58 / 5.92 | 0.37 / 1.52 | 0.49 / 1.03 / 1.23 | 5987 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.81 / 4.64 / 21.25 | 1.36 / 2.63 | 5.26 / 7.38 / 11.03 | 6229 |
| 250 | 4 | 59.23 / 61.57 / 61.57 | 0 | 1.99 / 5.19 / 20.02 | 1.41 / 2.52 | 3.19 / 5.22 / 11.38 | 8546 |
| 500 | 3 | 115.69 / 115.69 / 115.69 | 0 | 1.93 / 4.99 / 15.21 | 1.36 / 2.57 | 2.78 / 4.25 / 5.08 | 6492 |
| 1000 | 2 | 49.17 / 49.17 / 49.17 | 0 | 1.83 / 4.27 / 16.94 | 1.34 / 2.59 | 4.89 / 6.38 / 6.44 | 8645 |
| 2000 | 1 | 27.25 / 27.25 / 27.25 | 0 | 2.11 / 7.97 / 38.93 | 1.41 / 4.95 | 3.93 / 6.34 / 6.45 | 5827 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.48 | 438.4 | 146.1 | 25.2 / 34.0 | 161.7 / 245.7 | 14.7 / 16.1 | 30.9 / 49.8 | 52 / 78 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.45 | 440.6 | 146.9 | 30.3 / 37.4 | 169.3 / 238.9 | 16.9 / 19.0 | 32.7 / 49.8 | 97 / 129 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.24 | 457.6 | 152.5 | 38.2 / 47.8 | 188.3 / 258.1 | 20.1 / 23.4 | 34.5 / 69.5 | 193 / 236 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 9.16 | 262.0 | 87.3 | 18.8 / 25.5 | 247.8 / 347.4 | 9.3 / 9.8 | 32.5 / 79.6 | 52 / 75 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.74 | 274.5 | 91.5 | 21.7 / 26.3 | 254.3 / 346.2 | 10.1 / 10.6 | 34.1 / 59.7 | 89 / 122 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.75 | 274.3 | 91.4 | 25.8 / 31.5 | 247.3 / 359.1 | 11.7 / 12.5 | 33.7 / 69.4 | 170 / 219 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.34 | 449.6 | 149.9 | 24.7 / 33.1 | 155.6 / 199.3 | 13.7 / 15.1 | 33.6 / 49.8 | 51 / 77 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.01 | 479.1 | 159.7 | 28.8 / 35.4 | 176.0 / 219.1 | 15.7 / 17.6 | 38.3 / 59.7 | 97 / 137 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.94 | 485.6 | 161.9 | 36.8 / 45.6 | 196.1 / 228.7 | 19.2 / 22.1 | 40.8 / 59.6 | 193 / 239 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 6.64 | 361.2 | 120.4 | 18.2 / 25.0 | 227.4 / 318.6 | 8.6 / 9.1 | 22.1 / 39.9 | 52 / 81 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 6.13 | 391.5 | 130.5 | 21.5 / 25.8 | 227.3 / 308.8 | 9.4 / 9.9 | 24.0 / 39.9 | 96 / 129 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 6.73 | 356.6 | 118.9 | 25.0 / 29.0 | 219.9 / 299.5 | 11.0 / 11.7 | 21.6 / 59.8 | 163 / 216 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.69 | 312.1 | 104.0 | 17.4 / 24.9 | 189.4 / 249.1 | 7.4 / 7.7 | 23.2 / 49.8 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 7.10 | 338.1 | 112.7 | 20.7 / 25.7 | 205.0 / 249.0 | 8.2 / 8.7 | 25.6 / 39.9 | 99 / 142 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 7.22 | 332.3 | 110.8 | 25.6 / 32.4 | 213.1 / 267.3 | 9.6 / 10.2 | 26.0 / 49.7 | 195 / 229 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 22.39 | 107.2 | 35.7 | 25.1 / 28.8 | 101.9 / 342.4 | 16.1 / 17.3 | 11.7 / 93.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.12 | 132.4 | 44.1 | 29.4 / 34.1 | 124.3 / 358.8 | 17.5 / 18.8 | 16.6 / 107.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.71 | 135.5 | 45.2 | 36.9 / 44.9 | 134.7 / 377.4 | 19.9 / 21.6 | 16.4 / 108.7 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 41.47 | 57.9 | 19.3 | 24.1 / 28.9 | 32.2 / 187.0 | 15.4 / 16.9 | 5.6 / 108.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 19.70 | 121.8 | 40.6 | 30.3 / 35.2 | 72.1 / 279.5 | 17.7 / 18.7 | 11.4 / 93.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 18.13 | 132.4 | 44.1 | 38.6 / 46.3 | 81.9 / 249.5 | 21.3 / 22.9 | 11.2 / 93.6 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.05 | 340.3 | 113.4 | 17.0 / 19.6 | 102.6 / 221.2 | 8.2 / 9.0 | 16.6 / 27.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.26 | 563.2 | 187.7 | 21.6 / 25.7 | 135.8 / 193.6 | 10.3 / 11.5 | 21.1 / 28.6 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 3.66 | 655.6 | 218.5 | 26.5 / 32.9 | 166.0 / 218.5 | 12.8 / 14.2 | 25.4 / 43.0 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 13.31 | 180.3 | 60.1 | 14.5 / 16.7 | 189.8 / 315.0 | 7.3 / 8.0 | 34.8 / 69.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 12.45 | 192.8 | 64.3 | 17.9 / 21.0 | 208.0 / 333.9 | 8.1 / 8.5 | 37.7 / 78.0 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 11.19 | 214.4 | 71.5 | 23.0 / 29.4 | 207.3 / 317.3 | 10.3 / 11.3 | 38.7 / 61.9 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
