# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-02 (9cf5ff5).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, FreeBSD x86_64, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe`; use per-request CPU cost and memory to compare MyPi's own overhead. Memory figures use native OS counters (RSS on Linux, PrivateUsage on Windows, phys_footprint on macOS) and are best compared within the same platform.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 30.94 ms | 28.90 ms | 30.33 ms | 30.32 ms | 29.41 ms | 145.91 ms | 211.19 ms | 121.55 ms | 855.33 ms |
| Warm start (attaching to running server) | 12.13 ms | 8.29 ms | 9.69 ms | 9.12 ms | 8.88 ms | 60.69 ms | 621.50 ms | 69.65 ms | 70.37 ms |
| Total wall time (requests) | 43.9s (3850 req) | 71.5s (3850 req) | 32.6s (3850 req) | 95.3s (3850 req) | 60.1s (3850 req) | 241.5s (3850 req) | 403.0s (3850 req) | 70.0s (3850 req) | 97.6s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 20.02 ms / 0.20% | 46.27 ms / 0.46% | 12.00 ms / 0.12% | 63.28 ms / 0.63% | 34.76 ms / 0.35% | 21.58 ms / 0.22% | 39.91 ms / 0.40% | 17.09 ms / 0.17% | 34.57 ms / 0.35% |
| TUI CPU cost (ms/req / steady-60fps core share) | 7.82 ms / 3.41% | 8.21 ms / 3.80% | 5.39 ms / 2.39% | 7.44 ms / 2.93% | 7.76 ms / 3.43% | 6.75 ms / 1.70% | 12.96 ms / 3.38% | 7.32 ms / 2.87% | 15.89 ms / 6.65% |
| Server burst CPU (avg / peak) | 181.2% / 284.1% | 254.0% / 369.5% | 147.8% / 269.6% | 259.2% / 369.5% | 227.7% / 352.2% | 34.8% / 155.5% | 38.3% / 185.0% | 96.7% / 197.5% | 141.1% / 262.3% |
| Per-process TUI burst CPU (avg / peak) | 24.3% / 64.9% | 13.6% / 69.9% | 24.0% / 55.0% | 8.9% / 39.8% | 16.4% / 54.9% | 3.7% / 38.9% | 4.1% / 54.7% | 14.8% / 38.2% | 22.2% / 57.8% |
| Server RSS (avg / peak) | 42.7 / 78.4 MB | 25.8 / 58.9 MB | 40.9 / 70.8 MB | 27.8 / 58.6 MB | 24.2 / 55.5 MB | 25.9 / 39.1 MB | 25.5 / 40.1 MB | 26.1 / 32.2 MB | 34.8 / 46.0 MB |
| Per-process TUI RSS (avg / peak) | 11.2 / 18.5 MB | 7.7 / 13.1 MB | 9.8 / 17.6 MB | 7.0 / 13.3 MB | 6.7 / 11.8 MB | 5.5 / 14.4 MB | 5.4 / 14.0 MB | 9.9 / 17.2 MB | 9.3 / 19.5 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.12% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 7.68 ~ 16.76 ms | 5.93 ~ 13.61 ms | 5.64 ~ 11.09 ms | 7.54 ~ 16.56 ms | 6.86 ~ 16.28 ms | 50.36 ~ 75.08 ms | 74.75 ~ 168.59 ms | 14.22 ~ 60.03 ms | 24.98 ~ 60.16 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 1 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.74 ms | 0.75 ms | 0.42 ms | 0.59 ms | 0.65 ms | 0.35 ms | 0.45 ms | 0.48 ms | 2.28 ms |
| Isolated scroll p99 (real terminal writes) | 2.90 ms | 2.87 ms | 2.44 ms | 3.74 ms | 3.04 ms | 1.36 ms | 2.31 ms | 2.39 ms | 6.05 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 2.05 / 6.77 / 17.22 ms | 1.91 / 7.98 / 17.84 ms | 1.15 / 4.96 / 12.46 ms | 1.02 / 5.04 / 12.80 ms | 1.84 / 6.40 / 22.17 ms | 0.67 / 29.98 / 129.73 ms | 1.14 / 39.69 / 239.37 ms | 0.93 / 33.02 / 179.77 ms | 2.75 / 83.46 / 161.82 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.68 / 1.45 / 4.48 | 0.67 / 1.32 | 2.46 / 3.12 / 3.29 | 7165 |
| 250 | 4 | 14.12 / 18.92 / 18.92 | 0 | 0.77 / 1.74 / 3.06 | 0.75 / 1.65 | 1.41 / 2.22 / 2.73 | 8397 |
| 500 | 3 | 16.76 / 16.76 / 16.76 | 0 | 0.80 / 1.74 / 2.99 | 0.77 / 1.62 | 1.18 / 2.03 / 2.06 | 6716 |
| 1000 | 2 | 9.99 / 9.99 / 9.99 | 0 | 0.67 / 1.68 / 2.61 | 0.66 / 1.55 | 2.53 / 3.22 / 3.25 | 8668 |
| 2000 | 1 | 7.68 / 7.68 / 7.68 | 0 | 0.74 / 2.90 / 3.49 | 0.73 / 2.90 | 1.77 / 3.22 / 3.43 | 5880 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.75 / 1.97 / 4.53 | 0.74 / 1.92 | 3.02 / 5.10 / 5.25 | 6633 |
| 250 | 4 | 12.68 / 13.03 / 13.03 | 0 | 0.78 / 1.64 / 3.40 | 0.77 / 1.47 | 1.80 / 2.03 / 3.23 | 8272 |
| 500 | 3 | 13.61 / 13.61 / 13.61 | 0 | 0.80 / 2.31 / 3.06 | 0.78 / 2.16 | 2.25 / 3.91 / 4.23 | 5869 |
| 1000 | 2 | 7.58 / 7.58 / 7.58 | 0 | 0.75 / 2.11 / 4.29 | 0.75 / 2.01 | 3.85 / 5.23 / 5.29 | 8807 |
| 2000 | 1 | 5.93 / 5.93 / 5.93 | 0 | 0.75 / 2.87 / 3.31 | 0.74 / 2.81 | 1.15 / 2.05 / 2.24 | 5517 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 1.16 / 2.90 | 0.44 / 1.07 | 2.24 / 2.40 / 2.48 | 7044 |
| 250 | 4 | 10.64 / 11.98 / 11.98 | 0 | 0.45 / 1.08 / 2.66 | 0.43 / 0.95 | 1.21 / 1.33 / 1.68 | 8701 |
| 500 | 3 | 11.09 / 11.09 / 11.09 | 0 | 0.50 / 1.19 / 2.50 | 0.47 / 1.08 | 1.15 / 1.65 / 1.88 | 6073 |
| 1000 | 2 | 8.42 / 8.42 / 8.42 | 0 | 0.42 / 1.57 / 2.73 | 0.40 / 1.54 | 2.26 / 2.88 / 2.89 | 8426 |
| 2000 | 1 | 5.64 / 5.64 / 5.64 | 0 | 0.42 / 2.44 / 2.98 | 0.41 / 2.45 | 0.72 / 2.13 / 2.15 | 5322 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.60 / 1.84 / 6.83 | 0.54 / 1.77 | 4.20 / 5.25 / 5.53 | 6790 |
| 250 | 4 | 16.56 / 17.61 / 17.61 | 0 | 0.57 / 1.78 / 4.28 | 0.51 / 1.57 | 2.38 / 4.10 / 4.65 | 8201 |
| 500 | 3 | 12.58 / 12.58 / 12.58 | 0 | 0.66 / 2.65 / 4.12 | 0.57 / 2.36 | 1.81 / 6.05 / 7.01 | 6386 |
| 1000 | 2 | 7.70 / 7.70 / 7.70 | 0 | 0.58 / 2.63 / 4.92 | 0.52 / 2.62 | 1.86 / 5.89 / 6.22 | 6507 |
| 2000 | 1 | 7.54 / 7.54 / 7.54 | 0 | 0.59 / 3.74 / 5.01 | 0.53 / 3.71 | 1.19 / 3.07 / 3.31 | 5391 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.72 / 1.76 / 4.55 | 0.70 / 1.57 | 2.72 / 4.12 / 4.33 | 6793 |
| 250 | 4 | 16.28 / 17.82 / 17.82 | 0 | 0.70 / 1.62 / 2.67 | 0.68 / 1.38 | 1.53 / 2.88 / 3.06 | 7984 |
| 500 | 3 | 13.90 / 13.90 / 13.90 | 0 | 0.79 / 2.01 / 2.92 | 0.76 / 1.88 | 1.19 / 2.26 / 2.68 | 6495 |
| 1000 | 2 | 10.14 / 10.14 / 10.14 | 0 | 0.66 / 1.46 / 4.08 | 0.64 / 1.27 | 3.38 / 4.04 / 4.23 | 8652 |
| 2000 | 1 | 6.86 / 6.86 / 6.86 | 0 | 0.65 / 3.04 / 3.50 | 0.64 / 3.04 | 1.14 / 2.28 / 2.39 | 5174 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.33 / 0.87 / 49.47 | 0.32 / 0.85 | 1.15 / 2.53 / 2.90 | 6020 |
| 250 | 4 | 75.08 / 76.54 / 76.54 | 0 | 0.37 / 0.99 / 52.91 | 0.37 / 0.91 | 1.17 / 1.26 / 1.43 | 7105 |
| 500 | 3 | 67.61 / 67.61 / 67.61 | 0 | 0.37 / 1.10 / 52.37 | 0.37 / 1.05 | 0.88 / 1.31 / 1.50 | 5400 |
| 1000 | 2 | 58.13 / 58.13 / 58.13 | 0 | 0.37 / 1.07 / 49.23 | 0.37 / 1.03 | 0.53 / 1.06 / 1.08 | 6218 |
| 2000 | 1 | 50.36 / 50.36 / 50.36 | 0 | 0.35 / 1.36 / 49.53 | 0.36 / 1.38 | 0.40 / 0.84 / 0.90 | 5225 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.78 / 2.50 / 86.05 | 0.73 / 1.83 | 3.75 / 5.91 / 6.48 | 5931 |
| 250 | 4 | 168.59 / 220.41 / 220.41 | 1 | 0.67 / 1.52 / 73.97 | 0.68 / 1.55 | 1.86 / 2.15 / 2.44 | 7357 |
| 500 | 3 | 108.20 / 108.20 / 108.20 | 0 | 0.74 / 1.91 / 76.40 | 0.72 / 1.87 | 1.43 / 2.57 / 2.87 | 5050 |
| 1000 | 2 | 91.12 / 91.12 / 91.12 | 0 | 0.63 / 1.80 / 68.67 | 0.62 / 1.73 | 1.41 / 1.89 / 2.83 | 6144 |
| 2000 | 1 | 74.75 / 74.75 / 74.75 | 0 | 0.45 / 2.31 / 68.09 | 0.46 / 2.36 | 0.94 / 1.86 / 1.98 | 5205 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.97 / 3.83 / 27.22 | 0.81 / 1.61 | 3.30 / 8.66 / 15.72 | 7186 |
| 250 | 4 | 43.45 / 57.90 / 57.90 | 0 | 0.76 / 1.74 / 15.95 | 0.66 / 1.38 | 1.26 / 2.65 / 3.32 | 7341 |
| 500 | 3 | 60.03 / 60.03 / 60.03 | 0 | 0.74 / 2.37 / 16.22 | 0.66 / 2.18 | 1.46 / 4.25 / 6.41 | 6072 |
| 1000 | 2 | 30.77 / 30.77 / 30.77 | 0 | 0.65 / 1.70 / 15.24 | 0.58 / 1.56 | 2.15 / 4.08 / 4.18 | 9083 |
| 2000 | 1 | 14.22 / 14.22 / 14.22 | 0 | 0.48 / 2.39 / 13.63 | 0.42 / 2.06 | 0.91 / 1.78 / 1.93 | 5065 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.75 / 6.44 / 20.54 | 1.37 / 4.36 | 3.98 / 17.43 / 22.85 | 6566 |
| 250 | 4 | 59.68 / 64.00 / 64.00 | 0 | 1.95 / 8.41 / 30.91 | 1.27 / 2.55 | 4.07 / 11.32 / 22.89 | 7490 |
| 500 | 3 | 60.16 / 60.16 / 60.16 | 0 | 1.93 / 6.31 / 17.02 | 1.28 / 2.76 | 4.11 / 7.72 / 12.09 | 6252 |
| 1000 | 2 | 24.98 / 24.98 / 24.98 | 0 | 1.80 / 3.72 / 17.63 | 1.30 / 2.27 | 4.47 / 5.61 / 5.78 | 8679 |
| 2000 | 1 | 41.32 / 41.32 / 41.32 | 0 | 2.28 / 6.05 / 16.12 | 1.31 / 4.43 | 3.11 / 4.52 / 5.09 | 5519 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.87 | 492.4 | 164.1 | 25.3 / 31.7 | 220.4 / 267.9 | 14.9 / 16.2 | 42.0 / 59.7 | 51 / 77 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.82 | 497.8 | 165.9 | 30.0 / 34.2 | 231.0 / 280.7 | 16.9 / 18.8 | 44.8 / 69.6 | 97 / 126 | 69 / 108 |
| 64 | 800 | 2400 | 800 | 0 | 4.96 | 483.7 | 161.2 | 37.4 / 43.9 | 234.5 / 287.4 | 20.1 / 22.9 | 43.7 / 69.4 | 188 / 226 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.20 | 461.7 | 153.9 | 18.8 / 27.1 | 261.6 / 309.3 | 9.2 / 9.5 | 31.2 / 49.9 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.05 | 474.8 | 158.3 | 21.9 / 27.9 | 257.9 / 299.1 | 9.9 / 10.4 | 32.8 / 49.8 | 97 / 129 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.11 | 469.4 | 156.5 | 26.6 / 33.6 | 257.0 / 308.0 | 11.5 / 12.2 | 33.1 / 59.6 | 189 / 220 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.14 | 466.7 | 155.6 | 24.3 / 30.6 | 153.7 / 189.3 | 13.7 / 15.1 | 33.0 / 49.8 | 50 / 76 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.76 | 503.9 | 168.0 | 28.7 / 34.1 | 165.9 / 209.2 | 15.7 / 17.7 | 36.8 / 49.8 | 98 / 133 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.59 | 522.3 | 174.1 | 37.0 / 44.4 | 181.0 / 238.2 | 19.4 / 22.4 | 38.9 / 59.6 | 192 / 233 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.96 | 267.9 | 89.3 | 18.0 / 26.1 | 223.2 / 279.0 | 8.5 / 8.9 | 29.3 / 49.8 | 52 / 79 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.21 | 292.2 | 97.4 | 21.0 / 26.8 | 234.5 / 298.7 | 9.4 / 9.8 | 31.4 / 49.8 | 99 / 124 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.07 | 297.5 | 99.2 | 26.1 / 32.2 | 233.1 / 307.3 | 11.1 / 12.0 | 32.0 / 59.6 | 192 / 231 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.97 | 401.7 | 133.9 | 17.5 / 26.2 | 211.1 / 269.0 | 7.5 / 7.9 | 26.3 / 49.8 | 52 / 82 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.38 | 446.5 | 148.8 | 20.9 / 26.9 | 222.2 / 295.9 | 8.2 / 8.7 | 29.3 / 49.7 | 99 / 138 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.11 | 470.0 | 156.7 | 25.2 / 31.7 | 237.1 / 286.6 | 9.7 / 10.6 | 31.5 / 49.6 | 195 / 242 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 21.03 | 114.1 | 38.0 | 19.2 / 22.9 | 50.7 / 186.8 | 10.3 / 11.5 | 7.6 / 93.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 14.10 | 170.2 | 56.7 | 25.1 / 30.3 | 83.6 / 217.9 | 12.8 / 14.0 | 9.9 / 62.4 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 13.32 | 180.1 | 60.0 | 35.4 / 43.2 | 85.5 / 249.1 | 17.2 / 18.9 | 10.7 / 109.3 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 26.34 | 91.1 | 30.4 | 19.5 / 23.0 | 80.7 / 374.1 | 11.2 / 12.4 | 11.7 / 109.1 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 25.39 | 94.5 | 31.5 | 26.5 / 31.5 | 82.5 / 341.6 | 14.5 / 15.7 | 12.7 / 109.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 22.06 | 108.8 | 36.3 | 40.5 / 49.8 | 97.3 / 435.3 | 22.1 / 23.5 | 14.8 / 109.0 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.06 | 297.7 | 99.2 | 17.5 / 20.5 | 113.4 / 240.9 | 8.7 / 9.3 | 18.8 / 30.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 5.38 | 446.0 | 148.7 | 21.3 / 26.0 | 173.7 / 232.3 | 9.6 / 10.5 | 30.3 / 39.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 5.76 | 416.7 | 138.9 | 28.7 / 34.1 | 171.8 / 236.9 | 13.0 / 13.9 | 28.4 / 43.8 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 12.57 | 190.9 | 63.6 | 14.7 / 17.0 | 174.8 / 338.3 | 7.9 / 8.8 | 32.1 / 56.5 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 11.43 | 209.9 | 70.0 | 18.2 / 21.8 | 191.0 / 357.5 | 8.9 / 9.9 | 35.5 / 67.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 11.97 | 200.4 | 66.8 | 23.4 / 28.4 | 190.6 / 327.5 | 11.2 / 12.6 | 35.9 / 74.6 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
