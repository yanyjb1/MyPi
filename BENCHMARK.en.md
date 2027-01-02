# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-02 (c0536ae).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (500 / 750 / 1000 / 1500 / 2000 turns), totaling 5,750 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, FreeBSD x86_64, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe`; use per-request CPU cost and memory to compare MyPi's own overhead. Memory figures use native OS counters (RSS on Linux, PrivateUsage on Windows, phys_footprint on macOS) and are best compared within the same platform.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 50.91 ms | 29.21 ms | 30.57 ms | 29.41 ms | 29.55 ms | 187.98 ms | 197.85 ms | 87.56 ms | 238.44 ms |
| Warm start (attaching to running server) | 10.04 ms | 8.46 ms | 9.81 ms | 8.85 ms | 8.64 ms | 81.77 ms | 71.15 ms | 22.21 ms | 55.26 ms |
| Total wall time (requests) | 79.5s (5750 req) | 94.2s (5750 req) | 51.3s (5750 req) | 189.9s (5750 req) | 156.4s (5750 req) | 566.9s (5750 req) | 461.3s (5750 req) | 83.8s (5750 req) | 214.4s (5750 req) |
| Server CPU cost (ms/req / est. @10s) | 31.50 ms / 0.32% | 43.66 ms / 0.44% | 17.26 ms / 0.17% | 100.61 ms / 1.01% | 76.07 ms / 0.76% | 81.82 ms / 0.82% | 60.29 ms / 0.60% | 24.11 ms / 0.24% | 64.11 ms / 0.64% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.24 ms / 3.44% | 6.14 ms / 2.85% | 5.04 ms / 2.39% | 6.52 ms / 3.13% | 10.37 ms / 6.00% | 11.36 ms / 3.35% | 9.58 ms / 3.02% | 5.34 ms / 2.41% | 14.46 ms / 7.18% |
| Server burst CPU (avg / peak) | 231.6% / 334.2% | 270.3% / 363.0% | 198.8% / 304.5% | 306.8% / 394.0% | 282.1% / 379.3% | 82.7% / 233.7% | 74.9% / 231.9% | 168.8% / 253.9% | 172.5% / 312.0% |
| Per-process TUI burst CPU (avg / peak) | 11.5% / 54.7% | 7.3% / 45.0% | 13.1% / 45.0% | 3.3% / 35.0% | 7.5% / 59.9% | 2.6% / 54.4% | 2.6% / 44.8% | 7.8% / 39.4% | 8.8% / 57.8% |
| Server RSS (avg / peak) | 33.5 / 57.1 MB | 29.2 / 49.5 MB | 32.0 / 49.5 MB | 28.1 / 49.2 MB | 26.1 / 49.5 MB | 31.2 / 36.9 MB | 26.7 / 35.6 MB | 30.5 / 34.5 MB | 33.1 / 37.5 MB |
| Per-process TUI RSS (avg / peak) | 11.7 / 21.0 MB | 8.0 / 17.1 MB | 10.3 / 19.2 MB | 7.5 / 16.2 MB | 7.2 / 14.9 MB | 6.5 / 18.4 MB | 6.6 / 17.4 MB | 12.1 / 19.0 MB | 11.5 / 22.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (750~2000 turns) | 8.00 ~ 25.05 ms | 6.52 ~ 20.11 ms | 5.95 ~ 14.31 ms | 6.93 ~ 17.62 ms | 8.95 ~ 20.96 ms | 72.73 ~ 135.41 ms | 63.05 ~ 102.19 ms | 11.54 ~ 29.55 ms | 35.67 ~ 63.92 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.81 ms | 0.57 ms | 0.83 ms | 0.64 ms | 1.40 ms | 0.80 ms | 1.12 ms | 0.55 ms | 1.82 ms |
| Isolated scroll p99 (real terminal writes) | 3.09 ms | 3.17 ms | 2.54 ms | 4.73 ms | 4.80 ms | 3.26 ms | 2.60 ms | 1.65 ms | 7.95 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.98 / 8.43 / 16.60 ms | 1.80 / 10.51 / 27.24 ms | 1.05 / 5.59 / 13.54 ms | 1.30 / 6.80 / 14.09 ms | 4.92 / 16.71 / 26.74 ms | 1.91 / 53.06 / 301.43 ms | 1.61 / 47.01 / 244.21 ms | 1.06 / 49.37 / 149.39 ms | 2.51 / 139.69 / 252.77 ms |
| Live typing under stream p80 / p99 / max (1 focused session, CJK/undo/completion) | 1.32 / 5.23 / 11.54 ms (4145) | 1.16 / 4.26 / 17.55 ms (4190) | 0.87 / 2.99 / 8.02 ms (4106) | 1.25 / 3.61 / 8.39 ms (4140) | 2.41 / 6.83 / 14.90 ms (4116) | 1.14 / 2.77 / 289.08 ms (5306) | 1.00 / 2.41 / 232.72 ms (5271) | 1.07 / 16.29 / 43.51 ms (3978) | 1.97 / 18.01 / 60.46 ms (4074) |
| 3s zero-gap typing burst after 2000 turns p80 / p99 / max | 0.59 / 1.00 / 2.94 ms (6081) | 0.58 / 1.15 / 3.52 ms (6339) | 0.59 / 0.92 / 3.13 ms (6073) | 0.76 / 1.35 / 3.74 ms (4800) | 1.12 / 1.95 / 3.80 ms (3196) | 0.64 / 1.16 / 62.61 ms (5479) | 0.60 / 1.02 / 54.66 ms (5853) | 0.45 / 1.24 / 13.78 ms (7512) | 1.98 / 9.62 / 72.16 ms (1585) |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 4e+01 / 5e+01 | — | 0 | 0.65 / 1.51 / 3.26 | 0.65 / 1.37 | 2.54 / 4.08 / 4.18 | 8157 |
| 750 | 4 | 3e+01 / 4e+01 | 25.05 / 28.95 / 28.95 | 0 | 0.71 / 1.72 / 2.87 | 0.70 / 1.64 | 1.53 / 2.67 / 3.72 | 6172 |
| 1000 | 3 | 3e+01 / 4e+01 | 14.29 / 14.29 / 14.29 | 0 | 0.71 / 1.72 / 3.12 | 0.70 / 1.71 | 1.27 / 1.87 / 2.46 | 6043 |
| 1500 | 2 | 3e+01 / 3e+01 | 13.65 / 13.65 / 13.65 | 0 | 0.74 / 2.41 / 3.28 | 0.72 / 2.35 | 1.32 / 2.62 / 3.46 | 6535 |
| 2000 | 1 | 3e+01 / 3e+01 | 8.00 / 8.00 / 8.00 | 0 | 0.81 / 3.09 / 4.19 | 0.74 / 3.09 | 0.99 / 2.88 / 3.29 | 5130 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 3e+01 / 4e+01 | — | 0 | 0.55 / 2.01 / 7.47 | 0.52 / 1.91 | 2.56 / 6.73 / 6.88 | 7962 |
| 750 | 4 | 3e+01 / 4e+01 | 20.11 / 23.21 / 23.21 | 0 | 0.53 / 2.13 / 4.83 | 0.51 / 2.00 | 1.89 / 3.67 / 5.20 | 5572 |
| 1000 | 3 | 3e+01 / 4e+01 | 9.56 / 9.56 / 9.56 | 0 | 0.59 / 2.11 / 2.73 | 0.56 / 1.91 | 1.17 / 1.88 / 3.81 | 6451 |
| 1500 | 2 | 2e+01 / 3e+01 | 9.86 / 9.86 / 9.86 | 0 | 0.56 / 2.86 / 5.18 | 0.54 / 2.60 | 0.72 / 1.71 / 1.99 | 6491 |
| 2000 | 1 | 2e+01 / 3e+01 | 6.52 / 6.52 / 6.52 | 0 | 0.57 / 3.17 / 3.70 | 0.55 / 3.02 | 4.56 / 5.47 / 6.17 | 4987 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 4e+01 / 4e+01 | — | 0 | 0.42 / 1.17 / 2.73 | 0.41 / 0.97 | 2.16 / 2.61 / 2.70 | 8279 |
| 750 | 4 | 3e+01 / 4e+01 | 14.31 / 19.50 / 19.50 | 0 | 0.43 / 1.38 / 2.48 | 0.42 / 1.34 | 1.46 / 2.21 / 2.33 | 6105 |
| 1000 | 3 | 3e+01 / 3e+01 | 10.07 / 10.07 / 10.07 | 0 | 0.47 / 1.43 / 2.94 | 0.43 / 1.30 | 1.12 / 1.71 / 1.95 | 6050 |
| 1500 | 2 | 3e+01 / 3e+01 | 11.31 / 11.31 / 11.31 | 0 | 0.39 / 1.31 / 2.91 | 0.38 / 1.12 | 2.47 / 3.07 / 3.08 | 8485 |
| 2000 | 1 | 3e+01 / 3e+01 | 5.95 / 5.95 / 5.95 | 0 | 0.83 / 2.54 / 3.05 | 0.46 / 2.55 | 1.38 / 2.90 / 3.18 | 5745 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 3e+01 / 4e+01 | — | 0 | 0.62 / 2.13 / 8.63 | 0.55 / 1.91 | 4.09 / 7.56 / 7.78 | 7655 |
| 750 | 4 | 3e+01 / 3e+01 | 17.62 / 30.86 / 30.86 | 0 | 0.61 / 2.20 / 3.72 | 0.55 / 2.04 | 2.50 / 4.83 / 5.50 | 5966 |
| 1000 | 3 | 3e+01 / 3e+01 | 9.78 / 9.78 / 9.78 | 0 | 0.65 / 2.84 / 4.42 | 0.57 / 2.65 | 2.97 / 5.49 / 5.63 | 6108 |
| 1500 | 2 | 2e+01 / 3e+01 | 9.42 / 9.42 / 9.42 | 0 | 0.56 / 1.95 / 6.57 | 0.49 / 1.90 | 4.83 / 7.23 / 7.49 | 8457 |
| 2000 | 1 | 2e+01 / 2e+01 | 6.93 / 6.93 / 6.93 | 0 | 0.64 / 4.73 / 7.25 | 0.56 / 4.31 | 3.88 / 5.83 / 6.15 | 5125 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 3e+01 / 4e+01 | — | 0 | 1.16 / 2.62 / 5.19 | 1.15 / 2.46 | 3.76 / 6.02 / 6.54 | 7829 |
| 750 | 4 | 3e+01 / 3e+01 | 20.96 / 28.65 / 28.65 | 0 | 1.23 / 3.08 / 4.82 | 1.21 / 2.85 | 2.85 / 4.37 / 4.51 | 6213 |
| 1000 | 3 | 3e+01 / 3e+01 | 13.55 / 13.55 / 13.55 | 0 | 1.27 / 3.10 / 4.69 | 1.24 / 2.97 | 2.50 / 5.64 / 6.73 | 6130 |
| 1500 | 2 | 2e+01 / 3e+01 | 10.73 / 10.73 / 10.73 | 0 | 1.30 / 3.60 / 5.23 | 1.27 / 3.46 | 1.84 / 4.08 / 4.74 | 6274 |
| 2000 | 1 | 2e+01 / 3e+01 | 8.95 / 8.95 / 8.95 | 0 | 1.40 / 4.80 / 5.80 | 1.35 / 4.50 | 4.17 / 6.75 / 7.11 | 5665 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 3e+01 / 3e+01 | — | 0 | 0.65 / 1.82 / 79.47 | 0.64 / 1.71 | 1.23 / 2.32 / 2.58 | 6022 |
| 750 | 4 | 3e+01 / 3e+01 | 135.41 / 156.19 / 156.19 | 0 | 0.68 / 1.77 / 70.75 | 0.67 / 1.69 | 1.46 / 2.69 / 3.99 | 5726 |
| 1000 | 3 | 3e+01 / 4e+01 | 117.64 / 117.64 / 117.64 | 0 | 0.70 / 2.27 / 69.81 | 0.69 / 1.98 | 1.50 / 2.75 / 3.02 | 4710 |
| 1500 | 2 | 3e+01 / 4e+01 | 89.92 / 89.92 / 89.92 | 0 | 0.68 / 2.58 / 73.40 | 0.67 / 2.52 | 1.85 / 3.86 / 3.93 | 5319 |
| 2000 | 1 | 3e+01 / 3e+01 | 72.73 / 72.73 / 72.73 | 0 | 0.80 / 3.26 / 62.88 | 0.77 / 3.23 | 1.81 / 3.49 / 3.60 | 5767 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 3e+01 / 3e+01 | — | 0 | 0.59 / 1.52 / 59.26 | 0.59 / 1.49 | 1.30 / 2.65 / 2.71 | 5848 |
| 750 | 4 | 3e+01 / 3e+01 | 102.19 / 107.99 / 107.99 | 0 | 0.58 / 1.61 / 59.76 | 0.58 / 1.59 | 1.20 / 2.30 / 2.54 | 5514 |
| 1000 | 3 | 3e+01 / 3e+01 | 86.13 / 86.13 / 86.13 | 0 | 0.61 / 1.63 / 57.67 | 0.61 / 1.65 | 0.85 / 1.98 / 2.38 | 4796 |
| 1500 | 2 | 3e+01 / 3e+01 | 72.93 / 72.93 / 72.93 | 0 | 0.62 / 2.00 / 58.13 | 0.62 / 1.97 | 1.05 / 2.05 / 2.09 | 5911 |
| 2000 | 1 | 2e+01 / 3e+01 | 63.05 / 63.05 / 63.05 | 0 | 1.12 / 2.60 / 54.15 | 1.11 / 2.56 | 1.29 / 2.21 / 2.30 | 5831 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 3e+01 / 3e+01 | — | 0 | 0.63 / 1.28 / 9.31 | 0.57 / 1.17 | 1.74 / 3.49 / 4.62 | 7584 |
| 750 | 4 | 3e+01 / 3e+01 | 29.55 / 46.22 / 46.22 | 0 | 0.54 / 1.65 / 10.36 | 0.50 / 1.37 | 0.94 / 2.79 / 3.12 | 5524 |
| 1000 | 3 | 3e+01 / 3e+01 | 26.09 / 26.09 / 26.09 | 0 | 0.58 / 1.70 / 10.83 | 0.52 / 1.44 | 0.92 / 2.15 / 3.58 | 5757 |
| 1500 | 2 | 3e+01 / 3e+01 | 14.29 / 14.29 / 14.29 | 0 | 0.64 / 1.99 / 11.55 | 0.57 / 1.45 | 1.50 / 3.64 / 5.58 | 6016 |
| 2000 | 1 | 3e+01 / 3e+01 | 11.54 / 11.54 / 11.54 | 0 | 0.55 / 1.65 / 6.41 | 0.50 / 1.49 | 0.94 / 1.26 / 1.41 | 5875 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Srv RSS avg/peak (MB) | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 3e+01 / 4e+01 | — | 0 | 1.75 / 7.28 / 77.12 | 1.35 / 3.75 | 4.15 / 26.35 / 130.05 | 6850 |
| 750 | 4 | 4e+01 / 4e+01 | 63.92 / 84.31 / 84.31 | 0 | 1.73 / 21.49 / 131.01 | 1.30 / 5.59 | 3.29 / 23.93 / 52.28 | 6267 |
| 1000 | 3 | 3e+01 / 3e+01 | 54.76 / 54.76 / 54.76 | 0 | 1.67 / 4.83 / 55.12 | 1.33 / 3.73 | 2.96 / 16.67 / 50.58 | 5621 |
| 1500 | 2 | 3e+01 / 3e+01 | 37.52 / 37.52 / 37.52 | 0 | 1.97 / 8.86 / 44.41 | 1.58 / 4.80 | 1.58 / 3.61 / 3.69 | 6436 |
| 2000 | 1 | 3e+01 / 3e+01 | 35.67 / 35.67 / 35.67 | 0 | 1.82 / 7.95 / 126.60 | 1.42 / 6.39 | 5.67 / 21.50 / 32.36 | 5451 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.23 | 458.9 | 153.0 | 24.4 / 31.9 | 227.5 / 278.0 | 16.2 / 18.5 | 44.5 / 69.7 | 51 / 70 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.19 | 462.2 | 154.1 | 28.9 / 35.1 | 229.3 / 278.6 | 18.6 / 22.5 | 45.2 / 69.4 | 96 / 122 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.40 | 444.2 | 148.1 | 34.7 / 41.6 | 231.5 / 278.0 | 22.1 / 27.1 | 45.2 / 79.5 | 189 / 225 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.71 | 420.0 | 140.0 | 18.8 / 27.2 | 220.8 / 263.9 | 9.4 / 10.0 | 37.6 / 59.7 | 52 / 80 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.26 | 456.7 | 152.2 | 22.5 / 28.7 | 230.0 / 278.2 | 10.3 / 10.8 | 42.8 / 68.4 | 99 / 139 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.08 | 472.1 | 157.4 | 27.8 / 33.5 | 230.1 / 271.4 | 12.0 / 12.9 | 48.1 / 79.5 | 188 / 232 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.19 | 572.8 | 190.9 | 23.8 / 32.7 | 190.5 / 239.1 | 15.2 / 17.6 | 43.6 / 69.7 | 52 / 72 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.04 | 593.9 | 198.0 | 27.9 / 35.0 | 198.1 / 253.1 | 17.5 / 21.4 | 46.5 / 69.6 | 99 / 129 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.11 | 583.8 | 194.6 | 35.5 / 42.7 | 208.0 / 258.6 | 21.5 / 27.0 | 47.0 / 69.6 | 177 / 226 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.49 | 282.6 | 94.2 | 17.8 / 25.9 | 218.0 / 269.0 | 8.6 / 9.0 | 34.2 / 59.8 | 52 / 76 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.33 | 288.0 | 96.0 | 21.5 / 26.7 | 232.5 / 288.8 | 9.5 / 10.0 | 36.6 / 69.7 | 100 / 136 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 7.59 | 316.2 | 105.4 | 27.7 / 32.4 | 232.0 / 283.7 | 11.3 / 12.2 | 40.2 / 78.6 | 194 / 233 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 6.65 | 360.8 | 120.3 | 17.4 / 25.9 | 250.8 / 338.0 | 7.6 / 8.1 | 36.1 / 49.9 | 51 / 78 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 6.35 | 378.2 | 126.1 | 20.2 / 26.5 | 257.0 / 347.7 | 8.3 / 8.8 | 37.3 / 59.5 | 91 / 125 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 6.38 | 376.4 | 125.5 | 25.0 / 29.4 | 254.3 / 356.0 | 9.8 / 10.7 | 37.2 / 79.2 | 189 / 244 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 17.51 | 137.0 | 45.7 | 18.5 / 21.3 | 127.5 / 463.4 | 10.6 / 11.7 | 17.3 / 124.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 15.70 | 152.9 | 51.0 | 24.4 / 29.8 | 141.4 / 334.9 | 13.0 / 14.4 | 17.8 / 123.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 15.64 | 153.4 | 51.1 | 34.2 / 43.1 | 143.6 / 362.3 | 17.7 / 19.6 | 17.7 / 108.7 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 24.59 | 97.6 | 32.5 | 19.2 / 23.1 | 71.2 / 279.7 | 11.0 / 12.2 | 12.7 / 109.2 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 26.26 | 91.4 | 30.5 | 27.1 / 31.2 | 63.8 / 296.8 | 15.0 / 16.4 | 11.4 / 109.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 22.07 | 108.7 | 36.2 | 39.2 / 47.9 | 80.1 / 311.3 | 22.4 / 24.4 | 14.4 / 108.7 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.25 | 564.5 | 188.2 | 15.4 / 17.5 | 151.6 / 237.9 | 8.7 / 9.6 | 27.3 / 41.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.50 | 533.2 | 177.7 | 19.0 / 21.8 | 148.0 / 200.6 | 10.5 / 11.6 | 27.2 / 39.4 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.31 | 556.8 | 185.6 | 24.3 / 29.3 | 172.6 / 248.8 | 12.6 / 13.8 | 30.6 / 54.2 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 13.39 | 179.3 | 59.8 | 14.6 / 16.6 | 187.1 / 305.8 | 7.5 / 8.2 | 36.2 / 58.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 12.55 | 191.3 | 63.8 | 17.5 / 19.9 | 196.0 / 302.5 | 8.9 / 10.0 | 37.7 / 70.0 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 14.33 | 167.4 | 55.8 | 24.6 / 29.3 | 182.8 / 351.9 | 11.6 / 12.8 | 35.6 / 69.6 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
