# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-31 (a70e115).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 28.00 ms | 29.87 ms | 30.57 ms | 29.20 ms | 29.77 ms | 188.85 ms | 177.22 ms | 84.83 ms | 80.69 ms |
| Warm start (attaching to running server) | 10.98 ms | 9.19 ms | 9.83 ms | 8.59 ms | 8.81 ms | 80.93 ms | 62.70 ms | 39.06 ms | 44.48 ms |
| Total wall time (requests) | 28.0s (3850 req) | 91.6s (3850 req) | 36.9s (3850 req) | 97.3s (3850 req) | 96.8s (3850 req) | 439.1s (3850 req) | 274.4s (3850 req) | 66.2s (3850 req) | 77.3s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 12.78 ms / 0.13% | 57.29 ms / 0.57% | 16.26 ms / 0.16% | 67.83 ms / 0.68% | 61.48 ms / 0.61% | 48.47 ms / 0.48% | 29.02 ms / 0.29% | 19.34 ms / 0.19% | 32.24 ms / 0.32% |
| TUI CPU cost (ms/req / steady-60fps core share) | 4.18 ms / 1.82% | 12.17 ms / 5.39% | 5.61 ms / 2.44% | 7.41 ms / 3.02% | 12.48 ms / 5.98% | 12.41 ms / 3.26% | 7.78 ms / 1.89% | 6.64 ms / 2.64% | 11.76 ms / 5.03% |
| Server burst CPU (avg / peak) | 184.5% / 283.0% | 244.5% / 373.5% | 176.4% / 259.7% | 272.1% / 389.0% | 248.0% / 364.1% | 42.7% / 175.1% | 40.8% / 143.7% | 117.0% / 203.0% | 166.2% / 283.1% |
| Per-process TUI burst CPU (avg / peak) | 22.3% / 45.0% | 16.4% / 69.7% | 22.3% / 50.0% | 8.4% / 35.0% | 15.9% / 64.9% | 3.6% / 61.4% | 4.0% / 38.9% | 15.1% / 35.4% | 20.9% / 59.0% |
| Server RSS (avg / peak) | 48.0 / 86.2 MB | 28.5 / 63.2 MB | 44.3 / 81.2 MB | 26.6 / 62.5 MB | 25.8 / 59.6 MB | 33.3 / 51.3 MB | 32.0 / 54.2 MB | 19.6 / 30.4 MB | 35.5 / 51.1 MB |
| Per-process TUI RSS (avg / peak) | 11.5 / 18.4 MB | 7.6 / 13.3 MB | 9.7 / 16.2 MB | 6.8 / 12.8 MB | 7.0 / 12.3 MB | 14.2 / 23.1 MB | 14.2 / 21.5 MB | 10.3 / 15.4 MB | 10.6 / 34.6 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 4.61 ~ 12.69 ms | 8.79 ~ 21.07 ms | 6.79 ~ 16.08 ms | 9.00 ~ 17.02 ms | 9.61 ~ 23.46 ms | 73.42 ~ 156.41 ms | 55.67 ~ 80.11 ms | 13.47 ~ 26.22 ms | 21.01 ~ 80.76 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.40 ms | 1.05 ms | 0.45 ms | 0.61 ms | 1.15 ms | 0.46 ms | 0.28 ms | 0.90 ms | 1.29 ms |
| Isolated scroll p99 (real terminal writes) | 1.62 ms | 4.11 ms | 2.75 ms | 3.41 ms | 4.07 ms | 2.14 ms | 1.60 ms | 5.78 ms | 4.02 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.05 / 4.64 / 8.19 ms | 2.97 / 11.60 / 20.31 ms | 0.98 / 4.93 / 10.47 ms | 1.25 / 5.71 / 10.52 ms | 2.83 / 9.04 / 25.18 ms | 1.08 / 38.92 / 201.99 ms | 0.76 / 21.19 / 118.94 ms | 0.88 / 15.21 / 170.08 ms | 2.17 / 36.53 / 139.61 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.36 / 0.82 / 2.05 | 0.36 / 0.79 | 1.52 / 1.91 / 2.26 | 6769 |
| 250 | 4 | 7.67 / 8.75 / 8.75 | 0 | 0.40 / 0.95 / 2.11 | 0.39 / 0.72 | 0.84 / 1.35 / 1.82 | 8444 |
| 500 | 3 | 12.69 / 12.69 / 12.69 | 0 | 0.46 / 1.15 / 1.82 | 0.44 / 1.04 | 1.03 / 1.43 / 1.63 | 6668 |
| 1000 | 2 | 6.41 / 6.41 / 6.41 | 0 | 0.36 / 0.77 / 1.91 | 0.36 / 0.75 | 1.91 / 2.12 / 2.14 | 8888 |
| 2000 | 1 | 4.61 / 4.61 / 4.61 | 0 | 0.40 / 1.62 / 2.18 | 0.39 / 1.62 | 0.68 / 1.30 / 1.46 | 5721 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.08 / 2.90 / 6.40 | 1.05 / 2.82 | 6.58 / 8.76 / 9.59 | 7237 |
| 250 | 4 | 21.07 / 22.66 / 22.66 | 0 | 1.12 / 2.74 / 5.73 | 1.08 / 2.33 | 2.90 / 3.15 / 3.68 | 8485 |
| 500 | 3 | 19.82 / 19.82 / 19.82 | 0 | 1.17 / 3.43 / 4.78 | 1.14 / 3.31 | 1.76 / 3.06 / 3.92 | 6083 |
| 1000 | 2 | 13.49 / 13.49 / 13.49 | 0 | 1.10 / 3.26 / 4.89 | 1.07 / 3.12 | 2.66 / 3.47 / 4.11 | 6479 |
| 2000 | 1 | 8.79 / 8.79 / 8.79 | 0 | 1.05 / 4.11 / 5.16 | 1.03 / 4.11 | 4.36 / 5.21 / 5.48 | 5281 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.46 / 1.19 / 2.90 | 0.45 / 1.10 | 2.16 / 2.61 / 2.67 | 6663 |
| 250 | 4 | 11.30 / 15.41 / 15.41 | 0 | 0.45 / 1.14 / 1.80 | 0.44 / 0.86 | 1.20 / 1.36 / 1.63 | 8307 |
| 500 | 3 | 16.08 / 16.08 / 16.08 | 0 | 0.52 / 1.35 / 2.60 | 0.48 / 1.18 | 0.95 / 1.55 / 1.65 | 6746 |
| 1000 | 2 | 8.24 / 8.24 / 8.24 | 0 | 0.43 / 1.18 / 2.55 | 0.42 / 1.04 | 2.31 / 2.83 / 2.86 | 9095 |
| 2000 | 1 | 6.79 / 6.79 / 6.79 | 0 | 0.45 / 2.75 / 3.10 | 0.44 / 2.75 | 0.81 / 2.22 / 2.31 | 5730 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.60 / 1.56 / 6.13 | 0.54 / 1.48 | 4.51 / 5.42 / 7.17 | 6961 |
| 250 | 4 | 16.88 / 26.78 / 26.78 | 0 | 0.63 / 2.07 / 3.58 | 0.54 / 1.61 | 2.33 / 4.79 / 5.41 | 8431 |
| 500 | 3 | 17.02 / 17.02 / 17.02 | 0 | 0.66 / 2.46 / 5.36 | 0.59 / 2.20 | 1.25 / 2.19 / 2.27 | 6253 |
| 1000 | 2 | 11.11 / 11.11 / 11.11 | 0 | 0.68 / 3.28 / 5.86 | 0.59 / 3.08 | 1.23 / 2.69 / 3.42 | 6970 |
| 2000 | 1 | 9.00 / 9.00 / 9.00 | 0 | 0.61 / 3.41 / 4.37 | 0.56 / 3.40 | 1.70 / 4.66 / 4.99 | 5748 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.23 / 2.65 / 6.27 | 1.21 / 2.62 | 4.37 / 6.38 / 6.45 | 6549 |
| 250 | 4 | 21.14 / 25.04 / 25.04 | 0 | 1.23 / 2.64 / 5.83 | 1.20 / 2.48 | 2.07 / 2.47 / 4.13 | 8014 |
| 500 | 3 | 23.46 / 23.46 / 23.46 | 0 | 1.31 / 3.12 / 4.39 | 1.28 / 2.93 | 2.66 / 4.17 / 4.56 | 6764 |
| 1000 | 2 | 16.84 / 16.84 / 16.84 | 0 | 1.22 / 2.64 / 5.45 | 1.20 / 2.56 | 4.89 / 5.88 / 6.42 | 8888 |
| 2000 | 1 | 9.61 / 9.61 / 9.61 | 0 | 1.15 / 4.07 / 5.57 | 1.14 / 4.07 | 3.44 / 4.75 / 4.85 | 5372 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.68 / 1.65 / 84.56 | 0.00 / 15.62 | 2.40 / 5.12 / 5.42 | 6065 |
| 250 | 4 | 156.41 / 176.22 / 176.22 | 0 | 0.70 / 2.85 / 95.88 | 0.00 / 15.62 | 1.93 / 3.10 / 3.51 | 7040 |
| 500 | 3 | 148.11 / 148.11 / 148.11 | 0 | 0.78 / 2.09 / 71.46 | 0.00 / 15.62 | 1.31 / 1.79 / 2.40 | 4992 |
| 1000 | 2 | 100.86 / 100.86 / 100.86 | 0 | 0.61 / 1.64 / 68.69 | 0.00 / 15.62 | 1.37 / 2.67 / 2.95 | 6101 |
| 2000 | 1 | 73.42 / 73.42 / 73.42 | 0 | 0.46 / 2.14 / 67.29 | 0.00 / 15.62 | 0.56 / 1.55 / 1.56 | 5393 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.34 / 0.86 / 67.00 | 0.00 / 15.62 | 1.23 / 2.60 / 2.88 | 6090 |
| 250 | 4 | 80.11 / 81.59 / 81.59 | 0 | 0.37 / 0.98 / 52.38 | 0.00 / 15.62 | 1.07 / 1.37 / 1.44 | 6956 |
| 500 | 3 | 74.01 / 74.01 / 74.01 | 0 | 0.50 / 1.34 / 53.69 | 0.00 / 15.62 | 0.63 / 1.21 / 1.37 | 5060 |
| 1000 | 2 | 62.79 / 62.79 / 62.79 | 0 | 0.39 / 1.29 / 51.90 | 0.00 / 15.62 | 0.76 / 1.12 / 1.45 | 5852 |
| 2000 | 1 | 55.67 / 55.67 / 55.67 | 0 | 0.28 / 1.60 / 47.10 | 0.00 / 15.62 | 1.06 / 1.49 / 1.50 | 5225 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.45 / 0.95 / 6.79 | 0.41 / 0.88 | 1.67 / 1.88 / 1.97 | 6987 |
| 250 | 4 | 19.69 / 20.91 / 20.91 | 0 | 0.64 / 1.42 / 10.35 | 0.56 / 1.17 | 1.02 / 2.23 / 2.28 | 7558 |
| 500 | 3 | 25.98 / 25.98 / 25.98 | 0 | 0.82 / 2.04 / 21.30 | 0.71 / 1.83 | 0.86 / 2.09 / 2.41 | 5725 |
| 1000 | 2 | 26.22 / 26.22 / 26.22 | 0 | 0.83 / 2.05 / 10.37 | 0.73 / 1.86 | 2.59 / 4.59 / 7.25 | 8896 |
| 2000 | 1 | 13.47 / 13.47 / 13.47 | 0 | 0.90 / 5.78 / 25.09 | 0.69 / 3.41 | 1.27 / 2.12 / 2.59 | 4936 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.38 / 3.99 / 321.65 | 1.04 / 2.02 | 3.78 / 10.21 / 95.94 | 6866 |
| 250 | 4 | 80.76 / 82.61 / 82.61 | 0 | 1.37 / 2.78 / 14.10 | 0.91 / 1.68 | 1.94 / 2.91 / 3.62 | 8188 |
| 500 | 3 | 34.89 / 34.89 / 34.89 | 0 | 1.52 / 5.67 / 35.05 | 1.06 / 2.93 | 2.35 / 10.76 / 13.18 | 5573 |
| 1000 | 2 | 32.09 / 32.09 / 32.09 | 0 | 1.32 / 4.25 / 15.02 | 0.94 / 1.78 | 3.64 / 3.96 / 4.02 | 8698 |
| 2000 | 1 | 21.01 / 21.01 / 21.01 | 0 | 1.29 / 4.02 / 10.02 | 0.86 / 2.69 | 2.69 / 4.95 / 6.27 | 5762 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.29 | 730.4 | 243.5 | 25.0 / 34.3 | 124.1 / 159.6 | 13.9 / 15.3 | 16.5 / 29.9 | 52 / 82 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 2.95 | 812.3 | 270.8 | 29.0 / 32.4 | 140.4 / 179.4 | 15.5 / 17.5 | 19.2 / 29.9 | 98 / 130 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 2.95 | 814.6 | 271.5 | 35.6 / 44.1 | 149.6 / 235.7 | 17.7 / 20.4 | 20.9 / 39.8 | 190 / 226 | 131 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.19 | 333.8 | 111.3 | 17.9 / 25.4 | 203.9 / 288.1 | 9.4 / 10.0 | 17.8 / 29.9 | 52 / 81 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 6.43 | 373.2 | 124.4 | 21.1 / 26.6 | 224.8 / 288.9 | 10.2 / 10.7 | 20.2 / 49.8 | 98 / 135 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.98 | 401.1 | 133.7 | 25.9 / 31.8 | 241.3 / 317.0 | 11.8 / 12.5 | 22.1 / 49.4 | 186 / 225 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.78 | 501.8 | 167.3 | 22.9 / 29.2 | 146.5 / 189.2 | 13.0 / 14.2 | 22.6 / 39.9 | 52 / 82 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.76 | 504.2 | 168.1 | 26.5 / 30.5 | 153.8 / 199.0 | 14.5 / 16.4 | 23.5 / 49.7 | 99 / 127 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 4.50 | 533.5 | 177.8 | 34.6 / 42.4 | 170.3 / 228.2 | 16.8 / 19.3 | 25.7 / 39.8 | 190 / 238 | 131 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.43 | 323.0 | 107.7 | 16.9 / 24.1 | 211.5 / 268.9 | 8.8 / 9.1 | 16.1 / 29.9 | 52 / 82 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 6.60 | 363.6 | 121.2 | 20.1 / 24.9 | 230.5 / 295.7 | 9.6 / 10.1 | 17.9 / 39.8 | 97 / 137 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 6.43 | 373.0 | 124.3 | 25.2 / 29.5 | 251.9 / 317.7 | 11.3 / 12.0 | 18.5 / 39.7 | 192 / 225 | 131 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.28 | 329.9 | 110.0 | 16.7 / 24.3 | 198.7 / 277.9 | 7.6 / 7.9 | 17.7 / 49.9 | 52 / 77 | 35 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 6.76 | 355.1 | 118.4 | 19.8 / 25.2 | 213.3 / 278.7 | 8.3 / 8.8 | 19.8 / 39.8 | 100 / 135 | 67 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 6.42 | 373.8 | 124.6 | 24.3 / 29.8 | 227.5 / 308.2 | 9.7 / 10.4 | 20.6 / 39.7 | 180 / 235 | 131 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 21.63 | 110.9 | 37.0 | 24.1 / 27.4 | 95.3 / 341.9 | 16.3 / 17.4 | 9.4 / 108.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 17.80 | 134.8 | 44.9 | 27.7 / 32.0 | 116.6 / 339.0 | 17.6 / 18.9 | 12.3 / 124.2 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 18.30 | 131.2 | 43.7 | 33.6 / 40.2 | 114.8 / 409.7 | 20.1 / 21.6 | 11.3 / 93.8 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 16.56 | 144.9 | 48.3 | 24.6 / 28.2 | 67.7 / 248.6 | 15.8 / 16.9 | 10.2 / 108.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 14.83 | 161.8 | 53.9 | 28.8 / 33.3 | 77.8 / 248.7 | 17.5 / 18.8 | 11.4 / 108.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 13.51 | 177.7 | 59.2 | 35.2 / 42.1 | 90.7 / 216.4 | 21.1 / 22.6 | 13.0 / 109.3 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.58 | 316.6 | 105.5 | 16.9 / 20.0 | 104.4 / 223.1 | 8.7 / 9.3 | 13.7 / 35.8 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.37 | 548.7 | 182.9 | 20.4 / 25.4 | 138.3 / 181.0 | 9.5 / 10.6 | 18.5 / 33.4 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 3.41 | 704.6 | 234.9 | 25.6 / 31.7 | 174.2 / 208.4 | 12.3 / 13.3 | 22.3 / 34.6 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.53 | 281.3 | 93.8 | 14.7 / 16.5 | 177.9 / 312.0 | 8.0 / 8.8 | 30.2 / 58.0 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 8.06 | 297.7 | 99.2 | 17.2 / 20.1 | 176.5 / 321.2 | 8.2 / 8.8 | 29.9 / 46.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 8.70 | 275.7 | 91.9 | 22.9 / 26.9 | 175.8 / 314.2 | 10.6 / 11.2 | 28.7 / 65.8 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
