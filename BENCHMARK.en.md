# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-21 (ce1c156).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 32.64 ms | 149.45 ms | 73.32 ms | 32.18 ms | 30.73 ms | 619.67 ms | 527.73 ms | 80.56 ms | 113.09 ms |
| Warm start (attaching to running server) | 11.08 ms | 9.69 ms | 8.36 ms | 7.65 ms | 8.41 ms | 88.57 ms | 75.59 ms | 34.16 ms | 45.61 ms |
| Total wall time (requests) | 39.7s (3850 req) | 46.0s (3850 req) | 22.4s (3850 req) | 30.4s (3850 req) | 41.7s (3850 req) | 383.3s (3850 req) | 303.3s (3850 req) | 47.2s (3850 req) | 71.8s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 16.05 ms / 0.16% | 19.03 ms / 0.19% | 8.27 ms / 0.08% | 12.44 ms / 0.12% | 17.29 ms / 0.17% | 27.57 ms / 0.28% | 23.43 ms / 0.23% | 11.77 ms / 0.12% | 26.36 ms / 0.26% |
| TUI CPU cost (ms/req / steady-60fps core share) | 8.16 ms / 4.12% | 8.93 ms / 4.13% | 4.03 ms / 1.87% | 5.71 ms / 2.67% | 8.88 ms / 4.74% | 12.81 ms / 4.52% | 10.98 ms / 3.84% | 6.37 ms / 2.89% | 12.92 ms / 5.95% |
| Server burst CPU (avg / peak) | 161.3% / 234.3% | 164.6% / 254.3% | 151.3% / 209.8% | 164.9% / 239.8% | 165.2% / 253.8% | 27.6% / 222.3% | 29.8% / 210.0% | 99.2% / 157.6% | 145.5% / 246.2% |
| Per-process TUI burst CPU (avg / peak) | 27.5% / 59.9% | 23.3% / 55.0% | 26.6% / 55.0% | 21.8% / 50.0% | 28.8% / 59.9% | 3.7% / 46.9% | 4.0% / 38.9% | 18.7% / 39.2% | 23.1% / 65.4% |
| Server RSS (avg / peak) | 38.6 / 75.2 MB | 26.6 / 59.3 MB | 42.9 / 75.3 MB | 25.4 / 59.1 MB | 26.2 / 55.6 MB | 33.3 / 45.7 MB | 28.1 / 45.6 MB | 21.5 / 28.5 MB | 32.0 / 47.0 MB |
| Per-process TUI RSS (avg / peak) | 10.6 / 25.5 MB | 7.1 / 22.1 MB | 9.2 / 22.1 MB | 6.4 / 11.8 MB | 6.3 / 15.4 MB | 13.1 / 17.7 MB | 13.5 / 17.8 MB | 8.1 / 16.0 MB | 8.0 / 23.4 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 1.50% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.10% |
| Session resume first-frame p80 (250~2000 turns) | 8.64 ~ 20.05 ms | 9.55 ~ 22.61 ms | 4.86 ~ 11.88 ms | 6.33 ~ 17.42 ms | 8.04 ~ 20.23 ms | 69.68 ~ 126.03 ms | 63.64 ~ 102.44 ms | 14.65 ~ 25.90 ms | 24.16 ~ 60.53 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.71 ms | 0.66 ms | 0.29 ms | 0.51 ms | 0.80 ms | 0.67 ms | 0.57 ms | 0.42 ms | 2.55 ms |
| Isolated scroll p99 (real terminal writes) | 2.17 ms | 2.51 ms | 1.39 ms | 1.95 ms | 2.78 ms | 2.70 ms | 2.44 ms | 1.76 ms | 12.94 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 2.30 / 9.47 / 24.85 ms | 2.17 / 7.09 / 13.05 ms | 0.65 / 3.63 / 9.30 ms | 1.01 / 3.24 / 6.00 ms | 2.21 / 7.14 / 20.14 ms | 7.77 / 59.17 / 546.57 ms | 6.46 / 57.53 / 223.91 ms | 0.82 / 23.16 / 254.55 ms | 2.38 / 111.89 / 221.16 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.05 / 1.48 / 2.52 | 0.97 / 1.25 | 1.28 / 2.40 / 2.46 | 12600 |
| 250 | 4 | 20.05 / 22.03 / 22.03 | 0 | 0.87 / 1.33 / 2.52 | 0.83 / 1.13 | 1.91 / 1.95 / 1.98 | 9894 |
| 500 | 3 | 19.64 / 19.64 / 19.64 | 0 | 0.78 / 1.35 / 1.95 | 0.76 / 1.21 | 0.86 / 1.20 / 1.52 | 5375 |
| 1000 | 2 | 11.46 / 11.46 / 11.46 | 0 | 1.05 / 1.72 / 3.04 | 0.97 / 1.54 | 1.52 / 1.84 / 1.89 | 13278 |
| 2000 | 1 | 8.64 / 8.64 / 8.64 | 0 | 0.71 / 2.17 / 2.39 | 0.71 / 2.17 | 0.91 / 1.89 / 2.21 | 5272 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.14 / 1.73 / 5.71 | 1.05 / 1.44 | 2.59 / 4.86 / 4.99 | 12335 |
| 250 | 4 | 19.66 / 31.78 / 31.78 | 0 | 0.85 / 1.83 / 3.61 | 0.79 / 1.63 | 1.43 / 4.45 / 6.11 | 5223 |
| 500 | 3 | 22.61 / 22.61 / 22.61 | 0 | 0.88 / 1.87 / 3.18 | 0.81 / 1.75 | 1.17 / 1.91 / 2.67 | 5834 |
| 1000 | 2 | 13.66 / 13.66 / 13.66 | 0 | 1.12 / 1.88 / 3.38 | 1.08 / 1.43 | 3.14 / 4.07 / 4.80 | 13537 |
| 2000 | 1 | 9.55 / 9.55 / 9.55 | 0 | 0.66 / 2.51 / 2.88 | 0.62 / 2.51 | 1.21 / 2.41 / 2.57 | 4987 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.46 / 0.59 / 1.52 | 0.42 / 0.51 | 0.91 / 1.71 / 1.93 | 11800 |
| 250 | 4 | 10.52 / 15.28 / 15.28 | 0 | 0.35 / 0.59 / 1.61 | 0.34 / 0.50 | 0.56 / 0.77 / 0.79 | 5760 |
| 500 | 3 | 11.88 / 11.88 / 11.88 | 0 | 0.36 / 0.66 / 1.98 | 0.35 / 0.55 | 0.51 / 0.65 / 1.13 | 5217 |
| 1000 | 2 | 6.94 / 6.94 / 6.94 | 0 | 0.36 / 0.61 / 0.88 | 0.36 / 0.57 | 0.57 / 0.68 / 0.96 | 12996 |
| 2000 | 1 | 4.86 / 4.86 / 4.86 | 0 | 0.29 / 1.39 / 1.60 | 0.29 / 1.37 | 0.38 / 1.23 / 2.22 | 5178 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.68 / 1.43 / 3.93 | 0.61 / 1.03 | 1.77 / 3.51 / 3.96 | 10730 |
| 250 | 4 | 14.84 / 15.82 / 15.82 | 0 | 0.58 / 1.29 / 3.27 | 0.53 / 1.06 | 0.83 / 1.22 / 1.81 | 5455 |
| 500 | 3 | 17.42 / 17.42 / 17.42 | 0 | 0.58 / 1.43 / 2.13 | 0.53 / 1.24 | 0.81 / 1.19 / 1.80 | 6046 |
| 1000 | 2 | 8.06 / 8.06 / 8.06 | 0 | 0.59 / 0.84 / 1.90 | 0.56 / 0.76 | 2.56 / 2.84 / 3.44 | 13539 |
| 2000 | 1 | 6.33 / 6.33 / 6.33 | 0 | 0.51 / 1.95 / 2.06 | 0.47 / 1.95 | 0.84 / 1.90 / 1.90 | 5203 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.09 / 1.86 / 4.92 | 1.04 / 1.44 | 2.41 / 5.98 / 6.65 | 12454 |
| 250 | 4 | 18.36 / 23.85 / 23.85 | 0 | 0.98 / 1.59 / 2.94 | 0.93 / 1.48 | 1.13 / 1.89 / 2.16 | 6056 |
| 500 | 3 | 20.23 / 20.23 / 20.23 | 0 | 0.98 / 1.78 / 3.80 | 0.95 / 1.55 | 1.18 / 1.68 / 2.03 | 5683 |
| 1000 | 2 | 15.03 / 15.03 / 15.03 | 0 | 1.15 / 1.71 / 3.50 | 1.12 / 1.46 | 1.95 / 2.90 / 2.97 | 13833 |
| 2000 | 1 | 8.04 / 8.04 / 8.04 | 0 | 0.80 / 2.78 / 3.25 | 0.79 / 2.78 | 1.31 / 2.56 / 2.92 | 4997 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.90 / 1.74 / 65.76 | 0.00 / 15.62 | 1.76 / 2.78 / 2.89 | 7647 |
| 250 | 4 | 126.03 / 129.65 / 129.65 | 0 | 0.89 / 1.52 / 70.29 | 0.00 / 15.62 | 1.18 / 1.47 / 1.75 | 5641 |
| 500 | 3 | 107.96 / 107.96 / 107.96 | 0 | 0.91 / 1.74 / 75.80 | 0.00 / 15.62 | 1.19 / 1.89 / 2.21 | 5342 |
| 1000 | 2 | 91.90 / 91.90 / 91.90 | 0 | 0.99 / 1.26 / 73.91 | 0.00 / 15.62 | 2.37 / 2.86 / 2.92 | 13560 |
| 2000 | 1 | 69.68 / 69.68 / 69.68 | 0 | 0.67 / 2.70 / 64.00 | 0.00 / 15.62 | 1.26 / 1.85 / 2.99 | 5250 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.79 / 1.54 / 54.64 | 0.00 / 15.62 | 1.94 / 2.67 / 2.91 | 9011 |
| 250 | 4 | 102.44 / 110.45 / 110.45 | 0 | 0.81 / 1.43 / 61.22 | 0.00 / 15.62 | 1.14 / 1.62 / 1.74 | 5750 |
| 500 | 3 | 88.50 / 88.50 / 88.50 | 0 | 0.77 / 1.49 / 57.00 | 0.00 / 15.62 | 1.08 / 1.47 / 1.69 | 5610 |
| 1000 | 2 | 71.18 / 71.18 / 71.18 | 0 | 0.83 / 1.02 / 57.84 | 0.00 / 15.62 | 1.90 / 2.17 / 2.27 | 13084 |
| 2000 | 1 | 63.64 / 63.64 / 63.64 | 0 | 0.57 / 2.44 / 55.20 | 0.00 / 15.62 | 0.66 / 1.65 / 2.55 | 4907 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.78 / 1.87 / 17.59 | 0.61 / 1.31 | 1.46 / 3.02 / 4.81 | 10477 |
| 250 | 4 | 21.31 / 30.04 / 30.04 | 0 | 0.66 / 4.02 / 17.61 | 0.52 / 1.26 | 1.31 / 6.10 / 27.39 | 5110 |
| 500 | 3 | 25.90 / 25.90 / 25.90 | 0 | 0.86 / 7.03 / 14.85 | 0.66 / 1.62 | 3.30 / 9.63 / 11.65 | 5214 |
| 1000 | 2 | 18.68 / 18.68 / 18.68 | 0 | 0.93 / 3.40 / 11.16 | 0.77 / 1.68 | 7.46 / 14.03 / 16.97 | 13651 |
| 2000 | 1 | 14.65 / 14.65 / 14.65 | 0 | 0.42 / 1.76 / 7.11 | 0.35 / 1.67 | 0.81 / 2.44 / 2.72 | 5309 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 2.45 / 5.70 / 38.30 | 1.47 / 3.73 | 2.28 / 3.60 / 4.32 | 11357 |
| 250 | 4 | 60.53 / 61.99 / 61.99 | 0 | 1.44 / 6.80 / 20.32 | 1.07 / 1.94 | 1.82 / 2.69 / 3.41 | 5300 |
| 500 | 3 | 41.96 / 41.96 / 41.96 | 0 | 1.52 / 7.64 / 20.78 | 1.11 / 2.04 | 3.94 / 10.60 / 15.02 | 5440 |
| 1000 | 2 | 26.47 / 26.47 / 26.47 | 0 | 1.74 / 4.87 / 26.02 | 1.19 / 2.42 | 3.67 / 12.01 / 12.16 | 5566 |
| 2000 | 1 | 24.16 / 24.16 / 24.16 | 0 | 2.55 / 12.94 / 23.80 | 2.07 / 12.53 | 2.40 / 8.85 / 17.04 | 5188 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.94 | 609.2 | 203.1 | 23.3 / 29.4 | 187.7 / 247.0 | 10.4 / 10.8 | 30.8 / 59.5 | 52 / 78 | 34 / 58 |
| 32 | 800 | 2400 | 800 | 0 | 3.91 | 614.4 | 204.8 | 26.8 / 31.6 | 197.3 / 249.1 | 11.7 / 12.4 | 31.8 / 49.7 | 96 / 122 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.99 | 602.1 | 200.7 | 33.7 / 39.2 | 197.0 / 249.1 | 14.3 / 15.3 | 32.1 / 59.6 | 193 / 220 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.20 | 333.4 | 111.1 | 16.7 / 23.8 | 119.5 / 208.8 | 6.8 / 7.1 | 18.0 / 39.8 | 52 / 79 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.66 | 424.3 | 141.4 | 19.4 / 24.5 | 147.2 / 219.2 | 7.7 / 8.1 | 22.7 / 49.7 | 97 / 128 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.07 | 473.6 | 157.9 | 24.8 / 29.5 | 163.4 / 257.6 | 9.4 / 10.0 | 24.9 / 49.7 | 189 / 253 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.18 | 574.0 | 191.3 | 22.8 / 27.6 | 81.2 / 169.6 | 10.6 / 11.4 | 13.9 / 29.9 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 2.65 | 906.1 | 302.0 | 25.9 / 35.1 | 128.7 / 179.4 | 11.6 / 13.3 | 22.6 / 39.5 | 100 / 128 | 66 / 106 |
| 64 | 800 | 2400 | 800 | 0 | 2.71 | 884.3 | 294.8 | 32.4 / 40.1 | 134.0 / 189.2 | 14.1 / 16.0 | 23.3 / 29.9 | 192 / 223 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.39 | 709.0 | 236.3 | 16.0 / 23.0 | 142.9 / 189.3 | 6.4 / 6.8 | 21.1 / 39.9 | 52 / 81 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.98 | 603.5 | 201.2 | 17.8 / 24.0 | 121.6 / 199.6 | 7.4 / 8.0 | 17.9 / 39.7 | 99 / 137 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.36 | 713.4 | 237.8 | 23.2 / 30.2 | 142.8 / 219.5 | 9.1 / 9.9 | 21.9 / 39.8 | 191 / 235 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.87 | 408.9 | 136.3 | 15.7 / 23.2 | 139.4 / 208.9 | 5.4 / 5.7 | 20.4 / 39.9 | 51 / 77 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.65 | 425.0 | 141.7 | 18.2 / 23.9 | 146.8 / 199.3 | 6.3 / 6.6 | 20.5 / 39.8 | 100 / 127 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.39 | 445.3 | 148.4 | 23.8 / 30.5 | 149.3 / 217.5 | 7.8 / 8.4 | 21.7 / 39.8 | 193 / 239 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 36.32 | 66.1 | 22.0 | 22.7 / 27.8 | 48.8 / 268.7 | 13.8 / 15.0 | 4.8 / 61.9 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 66.02 | 36.4 | 12.1 | 24.8 / 29.9 | 26.0 / 335.1 | 14.9 / 16.4 | 2.5 / 59.1 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 22.99 | 104.4 | 34.8 | 33.5 / 39.4 | 81.5 / 369.3 | 18.2 / 19.4 | 8.2 / 92.5 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 22.96 | 104.5 | 34.8 | 23.0 / 27.0 | 62.3 / 295.9 | 14.5 / 15.5 | 7.9 / 109.8 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 21.41 | 112.1 | 37.4 | 27.5 / 31.0 | 64.9 / 326.6 | 16.1 / 17.0 | 8.3 / 109.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 19.22 | 124.9 | 41.6 | 34.7 / 41.6 | 73.5 / 304.0 | 19.4 / 20.9 | 11.7 / 108.7 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.61 | 520.3 | 173.4 | 17.4 / 20.3 | 112.9 / 165.9 | 6.8 / 7.4 | 15.0 / 24.3 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 3.20 | 748.8 | 249.6 | 20.7 / 25.0 | 148.3 / 255.3 | 8.3 / 9.4 | 20.3 / 27.4 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 2.52 | 953.0 | 317.7 | 26.5 / 32.6 | 171.9 / 219.1 | 10.7 / 11.9 | 24.4 / 32.6 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 7.96 | 301.4 | 100.5 | 14.6 / 16.9 | 165.3 / 288.3 | 5.5 / 6.7 | 30.7 / 52.1 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 8.13 | 295.3 | 98.4 | 16.7 / 19.5 | 170.7 / 327.0 | 6.5 / 8.2 | 31.3 / 48.4 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 7.99 | 300.3 | 100.1 | 22.1 / 26.8 | 181.2 / 318.8 | 8.7 / 10.1 | 32.6 / 56.3 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
