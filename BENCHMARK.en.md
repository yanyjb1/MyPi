# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-24 (1731858).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 32.31 ms | 71.58 ms | 75.50 ms | 33.16 ms | 110.75 ms | 691.54 ms | 524.60 ms | 109.88 ms | 109.54 ms |
| Warm start (attaching to running server) | 9.61 ms | 9.30 ms | 9.39 ms | 8.73 ms | 8.26 ms | 93.74 ms | 101.37 ms | 34.66 ms | 25.30 ms |
| Total wall time (requests) | 39.9s (3850 req) | 42.3s (3850 req) | 30.1s (3850 req) | 39.4s (3850 req) | 42.4s (3850 req) | 235.5s (3850 req) | 396.6s (3850 req) | 47.0s (3850 req) | 86.0s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 16.61 ms / 0.17% | 17.33 ms / 0.17% | 11.18 ms / 0.11% | 15.84 ms / 0.16% | 16.94 ms / 0.17% | 16.71 ms / 0.17% | 31.72 ms / 0.32% | 11.36 ms / 0.11% | 27.77 ms / 0.28% |
| TUI CPU cost (ms/req / steady-60fps core share) | 8.17 ms / 4.32% | 8.30 ms / 4.17% | 5.66 ms / 2.93% | 7.86 ms / 3.89% | 8.62 ms / 4.79% | 7.34 ms / 2.64% | 14.93 ms / 5.29% | 6.00 ms / 2.87% | 13.98 ms / 6.83% |
| Server burst CPU (avg / peak) | 166.0% / 244.5% | 163.1% / 249.6% | 150.2% / 214.8% | 160.2% / 244.7% | 159.4% / 246.5% | 27.5% / 230.8% | 30.6% / 212.6% | 96.5% / 160.5% | 127.1% / 245.0% |
| Per-process TUI burst CPU (avg / peak) | 27.2% / 54.9% | 24.0% / 54.9% | 27.1% / 50.0% | 23.8% / 60.0% | 27.6% / 64.9% | 3.4% / 39.0% | 4.2% / 54.4% | 19.0% / 36.9% | 20.7% / 54.5% |
| Server RSS (avg / peak) | 42.0 / 78.1 MB | 27.7 / 58.7 MB | 39.0 / 70.8 MB | 25.8 / 58.4 MB | 25.1 / 56.2 MB | 30.1 / 45.6 MB | 27.8 / 42.2 MB | 24.0 / 27.4 MB | 30.8 / 45.9 MB |
| Per-process TUI RSS (avg / peak) | 10.6 / 20.3 MB | 7.7 / 11.0 MB | 9.0 / 18.7 MB | 6.6 / 19.7 MB | 6.5 / 15.5 MB | 13.2 / 18.4 MB | 13.2 / 17.6 MB | 7.7 / 12.6 MB | 7.7 / 27.4 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 7.97 ~ 22.27 ms | 9.30 ~ 24.60 ms | 6.90 ~ 13.55 ms | 7.34 ~ 21.63 ms | 9.73 ~ 20.84 ms | 53.47 ~ 92.20 ms | 76.28 ~ 223.54 ms | 16.24 ~ 38.07 ms | 31.51 ~ 54.96 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 4 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.75 ms | 0.69 ms | 0.48 ms | 0.81 ms | 0.90 ms | 0.38 ms | 0.92 ms | 0.73 ms | 1.60 ms |
| Isolated scroll p99 (real terminal writes) | 2.15 ms | 2.08 ms | 2.08 ms | 2.58 ms | 2.65 ms | 1.66 ms | 3.17 ms | 3.36 ms | 17.59 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 2.46 / 10.40 / 22.08 ms | 2.24 / 7.07 / 16.93 ms | 1.41 / 4.47 / 10.17 ms | 1.66 / 4.80 / 10.32 ms | 2.55 / 6.89 / 13.80 ms | 2.75 / 27.26 / 227.56 ms | 8.01 / 67.51 / 394.95 ms | 1.51 / 30.97 / 214.19 ms | 2.73 / 166.37 / 270.88 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.10 / 1.53 / 2.78 | 1.04 / 1.33 | 1.22 / 1.86 / 2.09 | 12030 |
| 250 | 4 | 17.65 / 20.65 / 20.65 | 0 | 0.92 / 1.82 / 5.27 | 0.87 / 1.36 | 1.07 / 1.41 / 1.69 | 5780 |
| 500 | 3 | 22.27 / 22.27 / 22.27 | 0 | 0.93 / 2.10 / 8.76 | 0.89 / 1.47 | 1.01 / 1.49 / 1.82 | 5838 |
| 1000 | 2 | 10.52 / 10.52 / 10.52 | 0 | 0.95 / 1.58 / 3.66 | 0.91 / 1.27 | 1.16 / 1.45 / 1.46 | 12817 |
| 2000 | 1 | 7.97 / 7.97 / 7.97 | 0 | 0.75 / 2.15 / 2.36 | 0.74 / 2.15 | 0.85 / 1.94 / 1.96 | 5088 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.25 / 2.33 / 4.37 | 1.14 / 1.88 | 1.77 / 2.95 / 3.79 | 11833 |
| 250 | 4 | 18.47 / 18.61 / 18.61 | 0 | 1.03 / 1.94 / 4.07 | 0.92 / 1.62 | 1.47 / 2.25 / 2.77 | 6264 |
| 500 | 3 | 24.60 / 24.60 / 24.60 | 0 | 0.90 / 2.18 / 3.41 | 0.82 / 1.88 | 1.44 / 2.62 / 3.46 | 5604 |
| 1000 | 2 | 12.81 / 12.81 / 12.81 | 0 | 0.78 / 1.63 / 2.37 | 0.77 / 1.54 | 1.27 / 1.62 / 2.07 | 12991 |
| 2000 | 1 | 9.30 / 9.30 / 9.30 | 0 | 0.69 / 2.08 / 2.29 | 0.65 / 2.08 | 1.38 / 2.38 / 2.66 | 5108 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.66 / 1.20 / 2.56 | 0.61 / 0.83 | 1.42 / 1.92 / 2.05 | 12945 |
| 250 | 4 | 12.98 / 16.46 / 16.46 | 0 | 0.61 / 0.95 / 2.06 | 0.58 / 0.88 | 0.82 / 1.18 / 2.51 | 6512 |
| 500 | 3 | 13.55 / 13.55 / 13.55 | 0 | 0.57 / 1.03 / 1.82 | 0.56 / 0.93 | 0.71 / 0.85 / 0.98 | 5272 |
| 1000 | 2 | 7.69 / 7.69 / 7.69 | 0 | 0.54 / 0.81 / 1.17 | 0.54 / 0.80 | 0.80 / 0.85 / 0.90 | 13035 |
| 2000 | 1 | 6.90 / 6.90 / 6.90 | 0 | 0.48 / 2.08 / 2.33 | 0.45 / 2.09 | 0.50 / 1.82 / 1.93 | 5344 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.93 / 1.98 / 4.59 | 0.82 / 1.59 | 1.90 / 3.71 / 3.87 | 10980 |
| 250 | 4 | 17.36 / 29.88 / 29.88 | 0 | 0.91 / 2.30 / 4.81 | 0.80 / 1.89 | 1.35 / 2.16 / 4.43 | 5807 |
| 500 | 3 | 21.63 / 21.63 / 21.63 | 0 | 0.87 / 2.17 / 3.25 | 0.79 / 1.89 | 1.27 / 2.13 / 2.34 | 6084 |
| 1000 | 2 | 14.41 / 14.41 / 14.41 | 0 | 1.14 / 2.47 / 3.28 | 0.98 / 2.10 | 2.73 / 3.30 / 3.32 | 12583 |
| 2000 | 1 | 7.34 / 7.34 / 7.34 | 0 | 0.81 / 2.58 / 4.41 | 0.74 / 2.58 | 1.96 / 2.58 / 2.67 | 5199 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.20 / 2.31 / 5.92 | 1.12 / 1.66 | 1.62 / 1.89 / 2.60 | 13229 |
| 250 | 4 | 20.84 / 22.32 / 22.32 | 0 | 1.05 / 1.85 / 3.64 | 0.99 / 1.69 | 1.25 / 1.90 / 2.72 | 5663 |
| 500 | 3 | 18.39 / 18.39 / 18.39 | 0 | 1.04 / 1.93 / 2.69 | 1.00 / 1.83 | 1.36 / 1.70 / 2.16 | 5822 |
| 1000 | 2 | 13.64 / 13.64 / 13.64 | 0 | 0.79 / 1.55 / 2.33 | 0.78 / 1.41 | 1.31 / 1.50 / 1.86 | 13608 |
| 2000 | 1 | 9.73 / 9.73 / 9.73 | 0 | 0.90 / 2.65 / 3.07 | 0.86 / 2.65 | 1.27 / 2.82 / 2.87 | 5158 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.55 / 2.81 / 56.20 | 0.00 / 15.62 | 1.44 / 3.79 / 6.88 | 8741 |
| 250 | 4 | 92.20 / 95.57 / 95.57 | 0 | 0.57 / 1.16 / 53.31 | 0.00 / 15.62 | 0.74 / 1.44 / 2.08 | 5742 |
| 500 | 3 | 73.16 / 73.16 / 73.16 | 0 | 0.53 / 1.07 / 47.77 | 0.00 / 15.62 | 0.69 / 1.30 / 1.51 | 5969 |
| 1000 | 2 | 58.89 / 58.89 / 58.89 | 0 | 0.53 / 0.69 / 51.08 | 0.00 / 15.62 | 1.24 / 1.49 / 1.56 | 13736 |
| 2000 | 1 | 53.47 / 53.47 / 53.47 | 0 | 0.38 / 1.66 / 46.33 | 0.00 / 15.62 | 0.73 / 1.24 / 1.54 | 5275 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.19 / 4.42 / 81.93 | 0.00 / 15.62 | 1.87 / 5.81 / 17.41 | 8582 |
| 250 | 4 | 223.54 / 256.91 / 256.91 | 4 | 1.15 / 2.03 / 94.59 | 0.00 / 15.62 | 1.43 / 2.17 / 2.39 | 6353 |
| 500 | 3 | 118.20 / 118.20 / 118.20 | 0 | 1.08 / 2.12 / 73.47 | 0.00 / 15.62 | 1.45 / 1.84 / 2.13 | 5822 |
| 1000 | 2 | 94.66 / 94.66 / 94.66 | 0 | 1.23 / 1.85 / 69.04 | 0.00 / 15.62 | 2.62 / 3.05 / 3.40 | 13232 |
| 2000 | 1 | 76.28 / 76.28 / 76.28 | 0 | 0.92 / 3.17 / 65.71 | 0.00 / 15.62 | 1.17 / 2.74 / 2.80 | 5126 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.86 / 2.21 / 39.74 | 0.62 / 1.40 | 1.39 / 2.80 / 3.75 | 13015 |
| 250 | 4 | 38.07 / 39.74 / 39.74 | 0 | 0.54 / 2.98 / 15.29 | 0.47 / 1.21 | 0.62 / 1.50 / 2.39 | 5618 |
| 500 | 3 | 24.97 / 24.97 / 24.97 | 0 | 0.65 / 5.18 / 15.60 | 0.52 / 1.48 | 1.13 / 9.56 / 11.88 | 5416 |
| 1000 | 2 | 18.64 / 18.64 / 18.64 | 0 | 0.84 / 3.69 / 13.51 | 0.66 / 1.46 | 6.92 / 16.93 / 19.43 | 13243 |
| 2000 | 1 | 16.24 / 16.24 / 16.24 | 0 | 0.73 / 3.36 / 6.39 | 0.60 / 3.24 | 0.89 / 1.63 / 2.15 | 5281 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.40 / 6.74 / 50.13 | 1.60 / 2.84 | 2.60 / 4.21 / 7.97 | 11123 |
| 250 | 4 | 47.32 / 68.14 / 68.14 | 0 | 1.68 / 6.34 / 157.22 | 1.22 / 2.15 | 3.41 / 21.75 / 195.72 | 6422 |
| 500 | 3 | 54.96 / 54.96 / 54.96 | 0 | 1.57 / 11.22 / 126.50 | 1.18 / 2.24 | 8.53 / 33.17 / 47.55 | 5310 |
| 1000 | 2 | 31.51 / 31.51 / 31.51 | 0 | 3.06 / 66.50 / 138.00 | 1.96 / 7.30 | 4.56 / 11.51 / 130.34 | 13949 |
| 2000 | 1 | 33.46 / 33.46 / 33.46 | 0 | 1.60 / 17.59 / 59.65 | 1.35 / 3.63 | 1.97 / 34.54 / 57.55 | 5479 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.94 | 609.7 | 203.2 | 22.8 / 28.7 | 189.7 / 246.1 | 10.5 / 10.9 | 29.3 / 49.8 | 51 / 76 | 34 / 58 |
| 32 | 800 | 2400 | 800 | 0 | 4.16 | 577.5 | 192.5 | 26.8 / 30.8 | 182.4 / 247.7 | 11.8 / 12.5 | 27.9 / 49.3 | 98 / 131 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.91 | 613.2 | 204.4 | 33.8 / 39.8 | 203.3 / 268.2 | 14.3 / 15.3 | 31.0 / 58.9 | 189 / 234 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.83 | 496.6 | 165.5 | 16.6 / 24.1 | 147.2 / 258.3 | 7.0 / 7.3 | 21.1 / 39.8 | 51 / 80 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.62 | 520.0 | 173.3 | 18.9 / 24.5 | 161.3 / 258.1 | 7.9 / 8.5 | 22.7 / 39.8 | 98 / 127 | 66 / 106 |
| 64 | 800 | 2400 | 800 | 0 | 4.08 | 588.4 | 196.1 | 23.8 / 30.3 | 173.0 / 267.6 | 9.5 / 10.2 | 25.4 / 49.7 | 182 / 235 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.42 | 543.0 | 181.0 | 21.9 / 27.7 | 133.0 / 179.3 | 10.1 / 11.5 | 22.9 / 39.9 | 51 / 80 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 4.30 | 558.6 | 186.2 | 25.3 / 31.3 | 140.1 / 189.2 | 11.5 / 12.8 | 23.7 / 39.8 | 99 / 129 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.24 | 565.5 | 188.5 | 31.8 / 39.5 | 143.5 / 188.9 | 13.9 / 15.7 | 24.5 / 39.8 | 192 / 238 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.35 | 448.8 | 149.6 | 15.7 / 23.3 | 155.1 / 249.1 | 6.3 / 6.6 | 22.7 / 49.7 | 51 / 79 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.24 | 458.3 | 152.8 | 18.0 / 23.2 | 161.6 / 259.4 | 7.2 / 7.7 | 22.7 / 39.9 | 96 / 123 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.75 | 504.9 | 168.3 | 22.9 / 28.7 | 172.2 / 298.4 | 9.0 / 9.7 | 24.8 / 39.8 | 192 / 228 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 6.17 | 389.1 | 129.7 | 15.4 / 23.0 | 140.5 / 219.3 | 5.5 / 5.9 | 19.5 / 49.8 | 51 / 77 | 34 / 58 |
| 32 | 800 | 2400 | 800 | 0 | 5.82 | 412.3 | 137.4 | 17.9 / 23.1 | 148.9 / 249.1 | 6.4 / 6.8 | 19.8 / 39.7 | 97 / 130 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.87 | 408.9 | 136.3 | 21.7 / 28.3 | 144.9 / 259.4 | 7.8 / 8.5 | 19.9 / 39.5 | 196 / 225 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 18.66 | 128.6 | 42.9 | 23.6 / 26.5 | 48.9 / 217.9 | 14.5 / 15.6 | 6.5 / 77.7 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.46 | 130.0 | 43.3 | 27.0 / 30.6 | 51.1 / 202.6 | 15.9 / 16.8 | 5.4 / 46.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 16.76 | 143.2 | 47.7 | 34.3 / 41.2 | 60.2 / 248.6 | 18.2 / 19.3 | 5.2 / 62.7 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 20.50 | 117.1 | 39.0 | 22.7 / 27.4 | 100.5 / 394.1 | 14.3 / 15.4 | 12.5 / 109.4 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.97 | 126.5 | 42.2 | 26.7 / 31.3 | 110.7 / 357.8 | 15.9 / 17.1 | 14.1 / 109.8 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 17.83 | 134.6 | 44.9 | 33.4 / 40.0 | 117.5 / 386.7 | 19.2 / 20.7 | 14.5 / 109.6 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.51 | 435.6 | 145.2 | 16.6 / 19.8 | 135.0 / 231.9 | 6.8 / 7.3 | 17.0 / 27.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.92 | 488.0 | 162.7 | 20.6 / 24.7 | 148.7 / 253.1 | 8.5 / 9.6 | 19.7 / 31.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.39 | 546.2 | 182.1 | 25.2 / 30.5 | 156.1 / 239.0 | 11.0 / 12.3 | 20.9 / 35.0 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 11.53 | 208.2 | 69.4 | 13.4 / 15.4 | 144.3 / 298.1 | 5.8 / 7.2 | 24.4 / 51.0 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 10.36 | 231.6 | 77.2 | 16.1 / 18.8 | 144.2 / 290.9 | 7.0 / 8.3 | 24.9 / 51.3 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 10.67 | 224.9 | 75.0 | 21.7 / 26.0 | 141.7 / 265.8 | 9.1 / 10.6 | 24.8 / 51.7 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
