# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-02 (9d52bb8).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, FreeBSD x86_64, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe`; use per-request CPU cost and memory to compare MyPi's own overhead. Memory figures use native OS counters (RSS on Linux, PrivateUsage on Windows, phys_footprint on macOS) and are best compared within the same platform.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 30.10 ms | 51.48 ms | 30.73 ms | 27.99 ms | 49.39 ms | 184.90 ms | 178.15 ms | 137.45 ms | 117.71 ms |
| Warm start (attaching to running server) | 9.27 ms | 10.13 ms | 9.77 ms | 7.43 ms | 8.28 ms | 83.27 ms | 72.24 ms | 55.45 ms | 59.56 ms |
| Total wall time (requests) | 36.9s (3850 req) | 83.9s (3850 req) | 34.0s (3850 req) | 80.9s (3850 req) | 66.0s (3850 req) | 396.7s (3850 req) | 317.3s (3850 req) | 69.8s (3850 req) | 97.9s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 16.12 ms / 0.16% | 48.42 ms / 0.48% | 12.79 ms / 0.13% | 57.42 ms / 0.57% | 37.54 ms / 0.38% | 40.52 ms / 0.41% | 33.08 ms / 0.33% | 16.67 ms / 0.17% | 34.98 ms / 0.35% |
| TUI CPU cost (ms/req / steady-60fps core share) | 5.95 ms / 2.45% | 10.73 ms / 3.85% | 5.53 ms / 2.41% | 5.11 ms / 2.09% | 8.53 ms / 3.86% | 12.02 ms / 3.25% | 9.83 ms / 2.80% | 7.08 ms / 2.77% | 14.57 ms / 5.95% |
| Server burst CPU (avg / peak) | 174.7% / 276.5% | 226.0% / 357.4% | 150.7% / 261.4% | 278.0% / 394.3% | 223.8% / 354.2% | 39.2% / 177.3% | 40.1% / 147.3% | 94.9% / 187.0% | 139.5% / 271.4% |
| Per-process TUI burst CPU (avg / peak) | 22.0% / 54.9% | 16.8% / 54.9% | 23.5% / 50.0% | 6.7% / 30.0% | 16.0% / 55.0% | 3.9% / 52.3% | 4.0% / 53.2% | 14.3% / 35.9% | 20.5% / 59.0% |
| Server RSS (avg / peak) | 35.9 / 75.0 MB | 25.0 / 58.0 MB | 36.5 / 77.0 MB | 24.1 / 54.7 MB | 23.2 / 58.9 MB | 29.6 / 42.9 MB | 23.5 / 41.3 MB | 27.8 / 32.2 MB | 31.9 / 46.5 MB |
| Per-process TUI RSS (avg / peak) | 11.2 / 17.6 MB | 7.5 / 13.4 MB | 9.8 / 17.1 MB | 7.0 / 13.5 MB | 6.6 / 11.6 MB | 5.4 / 15.5 MB | 5.5 / 13.9 MB | 10.4 / 16.9 MB | 9.2 / 18.9 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 1.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 6.29 ~ 18.59 ms | 9.24 ~ 22.29 ms | 8.37 ~ 13.27 ms | 6.08 ~ 11.91 ms | 7.36 ~ 17.86 ms | 66.96 ~ 122.27 ms | 57.90 ~ 94.36 ms | 10.80 ~ 27.83 ms | 23.03 ~ 52.64 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.54 ms | 0.76 ms | 0.44 ms | 0.39 ms | 0.79 ms | 0.46 ms | 0.52 ms | 0.75 ms | 1.43 ms |
| Isolated scroll p99 (real terminal writes) | 1.78 ms | 4.44 ms | 2.56 ms | 2.37 ms | 3.24 ms | 2.19 ms | 1.92 ms | 2.02 ms | 5.15 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.37 / 5.92 / 9.95 ms | 2.15 / 10.50 / 23.09 ms | 0.79 / 5.40 / 18.41 ms | 0.65 / 3.40 / 7.10 ms | 2.18 / 8.17 / 17.92 ms | 1.14 / 45.13 / 211.81 ms | 0.91 / 32.26 / 148.63 ms | 0.95 / 17.15 / 272.67 ms | 2.39 / 89.96 / 190.11 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.52 / 1.20 / 3.09 | 0.51 / 1.12 | 1.80 / 2.53 / 2.70 | 6749 |
| 250 | 4 | 18.59 / 18.87 / 18.87 | 0 | 0.55 / 1.08 / 2.82 | 0.54 / 0.98 | 0.93 / 1.30 / 1.80 | 8402 |
| 500 | 3 | 13.93 / 13.93 / 13.93 | 0 | 0.56 / 1.37 / 2.46 | 0.55 / 1.23 | 0.91 / 1.52 / 1.77 | 6663 |
| 1000 | 2 | 7.43 / 7.43 / 7.43 | 0 | 0.49 / 0.98 / 2.07 | 0.48 / 0.87 | 2.11 / 2.64 / 2.73 | 9290 |
| 2000 | 1 | 6.29 / 6.29 / 6.29 | 0 | 0.54 / 1.78 / 2.55 | 0.53 / 1.78 | 0.95 / 1.61 / 1.68 | 5523 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.80 / 2.39 / 8.03 | 0.78 / 2.14 | 7.25 / 8.49 / 9.49 | 7232 |
| 250 | 4 | 18.29 / 20.45 / 20.45 | 0 | 0.79 / 2.20 / 6.74 | 0.76 / 2.06 | 3.33 / 4.37 / 5.33 | 8091 |
| 500 | 3 | 22.29 / 22.29 / 22.29 | 0 | 0.89 / 3.20 / 6.75 | 0.85 / 3.11 | 2.69 / 5.70 / 6.05 | 5765 |
| 1000 | 2 | 14.01 / 14.01 / 14.01 | 0 | 0.79 / 2.25 / 8.13 | 0.76 / 2.18 | 6.62 / 10.36 / 10.54 | 8810 |
| 2000 | 1 | 9.24 / 9.24 / 9.24 | 0 | 0.76 / 4.44 / 5.48 | 0.74 / 4.31 | 3.88 / 5.22 / 6.19 | 4530 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 1.25 / 2.96 | 0.44 / 1.03 | 2.31 / 2.64 / 2.68 | 7067 |
| 250 | 4 | 10.94 / 11.79 / 11.79 | 0 | 0.43 / 1.13 / 1.66 | 0.42 / 0.96 | 1.27 / 1.79 / 2.28 | 8190 |
| 500 | 3 | 13.27 / 13.27 / 13.27 | 0 | 0.51 / 1.32 / 2.70 | 0.47 / 1.18 | 0.85 / 1.25 / 1.35 | 6484 |
| 1000 | 2 | 8.80 / 8.80 / 8.80 | 0 | 0.41 / 1.50 / 3.18 | 0.40 / 1.17 | 2.25 / 2.93 / 3.02 | 9087 |
| 2000 | 1 | 8.37 / 8.37 / 8.37 | 0 | 0.44 / 2.56 / 3.07 | 0.43 / 2.56 | 0.69 / 2.04 / 2.15 | 6024 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.42 / 1.69 / 8.90 | 0.38 / 1.65 | 3.40 / 3.93 / 4.72 | 6691 |
| 250 | 4 | 11.91 / 11.97 / 11.97 | 0 | 0.44 / 1.56 / 4.62 | 0.40 / 1.41 | 1.59 / 4.52 / 4.83 | 8513 |
| 500 | 3 | 9.90 / 9.90 / 9.90 | 0 | 0.45 / 1.73 / 3.64 | 0.40 / 1.67 | 0.61 / 1.07 / 1.33 | 6221 |
| 1000 | 2 | 7.35 / 7.35 / 7.35 | 0 | 0.42 / 1.87 / 3.19 | 0.39 / 1.85 | 3.08 / 5.38 / 5.45 | 6699 |
| 2000 | 1 | 6.08 / 6.08 / 6.08 | 0 | 0.39 / 2.37 / 3.23 | 0.35 / 2.37 | 2.80 / 4.41 / 4.52 | 5540 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.80 / 1.80 / 4.48 | 0.79 / 1.73 | 1.98 / 4.32 / 5.94 | 6836 |
| 250 | 4 | 15.43 / 15.99 / 15.99 | 0 | 0.79 / 1.78 / 3.59 | 0.77 / 1.63 | 1.57 / 1.63 / 1.76 | 8224 |
| 500 | 3 | 17.86 / 17.86 / 17.86 | 0 | 0.90 / 2.19 / 3.08 | 0.86 / 1.95 | 1.23 / 2.19 / 2.47 | 6593 |
| 1000 | 2 | 9.04 / 9.04 / 9.04 | 0 | 0.82 / 2.39 / 3.86 | 0.81 / 2.36 | 1.98 / 3.30 / 3.35 | 6526 |
| 2000 | 1 | 7.36 / 7.36 / 7.36 | 0 | 0.79 / 3.24 / 3.79 | 0.78 / 3.25 | 2.09 / 3.46 / 4.18 | 5777 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.67 / 1.60 / 66.80 | 0.67 / 1.58 | 3.36 / 4.80 / 5.69 | 5952 |
| 250 | 4 | 122.27 / 123.57 / 123.57 | 0 | 0.74 / 1.78 / 72.06 | 0.73 / 1.71 | 1.77 / 2.34 / 3.03 | 6645 |
| 500 | 3 | 109.63 / 109.63 / 109.63 | 0 | 0.77 / 1.95 / 73.40 | 0.76 / 1.90 | 1.08 / 1.45 / 1.49 | 5506 |
| 1000 | 2 | 86.04 / 86.04 / 86.04 | 0 | 0.67 / 1.82 / 67.81 | 0.67 / 1.79 | 1.40 / 2.39 / 3.58 | 6324 |
| 2000 | 1 | 66.96 / 66.96 / 66.96 | 0 | 0.46 / 2.19 / 61.34 | 0.46 / 2.17 | 1.77 / 2.23 / 3.02 | 5027 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.55 / 1.30 / 55.38 | 0.54 / 1.29 | 1.92 / 3.93 / 4.30 | 6076 |
| 250 | 4 | 94.36 / 99.43 / 99.43 | 0 | 0.59 / 1.30 / 62.21 | 0.59 / 1.32 | 1.48 / 1.66 / 1.80 | 7122 |
| 500 | 3 | 88.75 / 88.75 / 88.75 | 0 | 0.65 / 1.70 / 58.75 | 0.64 / 1.68 | 1.07 / 1.85 / 2.10 | 5185 |
| 1000 | 2 | 75.53 / 75.53 / 75.53 | 0 | 0.61 / 1.79 / 54.80 | 0.61 / 1.73 | 1.48 / 2.38 / 2.48 | 6044 |
| 2000 | 1 | 57.90 / 57.90 / 57.90 | 0 | 0.52 / 1.92 / 54.81 | 0.52 / 1.88 | 1.26 / 1.42 / 1.54 | 5201 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 2.16 / 17.31 | 0.58 / 1.53 | 1.65 / 4.11 / 4.32 | 6672 |
| 250 | 4 | 25.12 / 26.43 / 26.43 | 0 | 0.85 / 1.99 / 15.86 | 0.76 / 1.46 | 1.91 / 3.38 / 3.67 | 7452 |
| 500 | 3 | 27.83 / 27.83 / 27.83 | 0 | 0.77 / 2.12 / 10.12 | 0.69 / 1.65 | 1.42 / 2.63 / 2.90 | 5626 |
| 1000 | 2 | 17.18 / 17.18 / 17.18 | 0 | 0.70 / 2.11 / 13.53 | 0.55 / 1.39 | 2.29 / 4.55 / 5.76 | 8686 |
| 2000 | 1 | 10.80 / 10.80 / 10.80 | 0 | 0.75 / 2.02 / 7.57 | 0.71 / 1.89 | 0.87 / 1.52 / 1.85 | 5128 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.69 / 4.58 / 17.90 | 1.25 / 2.64 | 4.13 / 6.25 / 9.86 | 6592 |
| 250 | 4 | 52.64 / 61.86 / 61.86 | 0 | 1.35 / 3.22 / 14.36 | 0.95 / 1.64 | 2.10 / 3.30 / 3.39 | 8518 |
| 500 | 3 | 38.72 / 38.72 / 38.72 | 0 | 1.75 / 4.72 / 17.32 | 1.30 / 2.81 | 3.37 / 5.88 / 8.44 | 6102 |
| 1000 | 2 | 24.85 / 24.85 / 24.85 | 0 | 1.84 / 3.84 / 17.22 | 1.36 / 2.56 | 5.07 / 10.23 / 13.49 | 8786 |
| 2000 | 1 | 23.03 / 23.03 / 23.03 | 0 | 1.43 / 5.15 / 15.28 | 1.20 / 4.72 | 0.28 / 0.32 / 0.32 | 5446 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.26 | 455.9 | 152.0 | 25.9 / 33.3 | 164.4 / 209.2 | 14.8 / 16.1 | 32.0 / 49.7 | 50 / 75 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.96 | 483.8 | 161.3 | 29.7 / 34.4 | 178.6 / 228.6 | 16.7 / 18.7 | 34.4 / 59.7 | 98 / 125 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.92 | 487.8 | 162.6 | 37.8 / 46.5 | 187.4 / 238.2 | 20.3 / 23.4 | 36.1 / 49.7 | 186 / 220 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.31 | 288.7 | 96.2 | 19.1 / 27.4 | 235.9 / 288.0 | 9.3 / 9.7 | 37.0 / 69.8 | 52 / 80 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 7.91 | 303.6 | 101.2 | 21.7 / 27.9 | 238.1 / 300.4 | 10.1 / 10.6 | 39.2 / 59.7 | 98 / 132 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 7.62 | 314.8 | 104.9 | 26.6 / 31.5 | 236.6 / 321.9 | 12.0 / 12.8 | 40.8 / 88.4 | 192 / 237 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.62 | 519.1 | 173.0 | 24.7 / 31.8 | 171.3 / 229.3 | 13.9 / 15.1 | 37.0 / 59.8 | 51 / 80 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.17 | 575.7 | 191.9 | 29.0 / 35.6 | 189.3 / 235.9 | 15.9 / 17.9 | 42.4 / 69.5 | 100 / 138 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.34 | 552.6 | 184.2 | 35.8 / 46.5 | 201.9 / 248.7 | 19.4 / 22.4 | 42.6 / 59.7 | 185 / 233 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.94 | 404.0 | 134.7 | 18.1 / 26.0 | 221.2 / 279.0 | 8.6 / 9.1 | 25.5 / 39.9 | 52 / 81 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.54 | 433.1 | 144.4 | 21.5 / 26.9 | 236.0 / 288.8 | 9.4 / 10.1 | 26.4 / 49.7 | 97 / 133 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.58 | 429.9 | 143.3 | 26.2 / 31.7 | 239.7 / 298.2 | 11.1 / 11.8 | 25.8 / 59.7 | 171 / 220 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.17 | 293.8 | 97.9 | 17.4 / 26.2 | 168.8 / 258.3 | 7.6 / 7.9 | 20.6 / 39.9 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 9.31 | 257.8 | 85.9 | 20.9 / 26.3 | 144.5 / 268.8 | 8.4 / 8.9 | 18.3 / 39.9 | 99 / 135 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.76 | 274.1 | 91.4 | 26.4 / 32.2 | 149.4 / 288.0 | 10.1 / 10.8 | 19.8 / 49.7 | 183 / 232 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 19.22 | 124.9 | 41.6 | 18.6 / 21.2 | 114.2 / 357.8 | 10.4 / 11.5 | 14.0 / 93.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 17.96 | 133.6 | 44.5 | 24.1 / 28.7 | 123.2 / 370.6 | 12.6 / 13.8 | 15.1 / 93.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 18.98 | 126.4 | 42.1 | 34.2 / 41.0 | 116.6 / 402.8 | 17.0 / 18.6 | 14.2 / 108.8 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 29.13 | 82.4 | 27.5 | 19.5 / 23.0 | 60.8 / 310.8 | 11.2 / 12.5 | 10.6 / 109.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 29.02 | 82.7 | 27.6 | 26.8 / 30.9 | 59.7 / 303.0 | 14.5 / 15.9 | 9.8 / 109.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 25.53 | 94.0 | 31.3 | 40.2 / 48.0 | 67.6 / 351.5 | 22.2 / 23.8 | 10.9 / 109.0 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.82 | 306.8 | 102.3 | 16.5 / 18.5 | 132.7 / 244.9 | 8.8 / 9.6 | 21.8 / 30.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.67 | 513.5 | 171.2 | 20.0 / 22.3 | 158.8 / 199.1 | 9.5 / 10.7 | 27.1 / 36.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 5.10 | 470.4 | 156.8 | 26.5 / 31.0 | 179.3 / 231.2 | 12.6 / 13.6 | 29.4 / 48.8 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 10.62 | 226.0 | 75.3 | 14.4 / 17.4 | 185.6 / 346.2 | 7.8 / 8.4 | 34.9 / 59.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 9.45 | 254.0 | 84.7 | 17.4 / 20.7 | 194.6 / 354.1 | 8.5 / 9.1 | 37.0 / 64.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 9.89 | 242.7 | 80.9 | 24.6 / 30.2 | 187.8 / 324.2 | 10.6 / 11.5 | 35.4 / 64.3 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
