# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2026-12-28 (4bee1f5).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (100 / 250 / 500 / 1000 / 2000 turns), totaling 3,850 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Android Termux is excluded because GitHub Actions has no native Android runner. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe` plus Windows' default 15.6 ms timer granularity; use per-request CPU cost and RSS to compare MyPi's own overhead.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.3 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 31.72 ms | 30.94 ms | 72.13 ms | 71.45 ms | 31.87 ms | 1046.17 ms | 476.93 ms | 90.90 ms | 154.46 ms |
| Warm start (attaching to running server) | 9.73 ms | 7.90 ms | 7.57 ms | 7.19 ms | 9.11 ms | 69.99 ms | 76.42 ms | 31.02 ms | 28.07 ms |
| Total wall time (requests) | 39.5s (3850 req) | 37.8s (3850 req) | 21.4s (3850 req) | 29.8s (3850 req) | 51.7s (3850 req) | 328.3s (3850 req) | 244.4s (3850 req) | 59.5s (3850 req) | 99.2s (3850 req) |
| Server CPU cost (ms/req / est. @10s) | 16.47 ms / 0.16% | 15.14 ms / 0.15% | 7.68 ms / 0.08% | 11.76 ms / 0.12% | 22.13 ms / 0.22% | 23.21 ms / 0.23% | 19.10 ms / 0.19% | 15.79 ms / 0.16% | 31.20 ms / 0.31% |
| TUI CPU cost (ms/req / steady-60fps core share) | 8.05 ms / 4.17% | 8.88 ms / 5.09% | 4.10 ms / 2.04% | 5.84 ms / 3.02% | 11.50 ms / 6.38% | 10.42 ms / 3.68% | 8.53 ms / 2.96% | 7.99 ms / 3.48% | 15.65 ms / 7.88% |
| Server burst CPU (avg / peak) | 166.4% / 238.8% | 159.8% / 249.8% | 147.7% / 204.8% | 159.2% / 254.8% | 169.1% / 254.3% | 27.2% / 223.1% | 30.1% / 215.3% | 105.0% / 163.7% | 122.5% / 232.9% |
| Per-process TUI burst CPU (avg / peak) | 27.0% / 55.0% | 29.7% / 70.0% | 27.0% / 50.0% | 22.0% / 50.0% | 29.1% / 59.9% | 3.6% / 54.4% | 3.9% / 45.3% | 19.1% / 43.5% | 20.9% / 47.4% |
| Server RSS (avg / peak) | 42.8 / 76.6 MB | 27.3 / 61.0 MB | 39.1 / 71.3 MB | 26.4 / 59.1 MB | 26.1 / 56.8 MB | 30.5 / 47.1 MB | 29.1 / 46.6 MB | 25.1 / 28.0 MB | 31.6 / 45.8 MB |
| Per-process TUI RSS (avg / peak) | 10.5 / 24.8 MB | 7.2 / 10.4 MB | 9.3 / 18.4 MB | 6.5 / 9.5 MB | 6.4 / 14.5 MB | 13.2 / 17.7 MB | 13.4 / 17.6 MB | 7.9 / 12.6 MB | 8.2 / 28.4 MB |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 1.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |
| Session resume first-frame p80 (250~2000 turns) | 7.96 ~ 23.88 ms | 7.62 ~ 18.49 ms | 5.11 ~ 8.88 ms | 5.54 ~ 14.70 ms | 11.86 ~ 29.76 ms | 68.12 ~ 92.43 ms | 57.13 ~ 81.31 ms | 22.41 ~ 60.25 ms | 35.17 ~ 51.07 ms |
| Session resume frames >200ms | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 | 0 / 10 |
| Isolated scroll p80 (real terminal writes) | 0.77 ms | 0.88 ms | 0.32 ms | 0.58 ms | 1.13 ms | 0.60 ms | 0.49 ms | 0.99 ms | 1.69 ms |
| Isolated scroll p99 (real terminal writes) | 2.33 ms | 2.24 ms | 1.44 ms | 2.13 ms | 3.29 ms | 2.26 ms | 2.05 ms | 3.51 ms | 29.55 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 2.91 / 8.72 / 22.90 ms | 2.80 / 8.29 / 16.49 ms | 0.93 / 4.20 / 8.53 ms | 1.10 / 3.79 / 8.81 ms | 3.27 / 8.59 / 19.11 ms | 5.32 / 44.01 / 273.93 ms | 4.19 / 39.57 / 199.64 ms | 1.39 / 55.47 / 186.33 ms | 3.43 / 147.49 / 277.72 ms |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.05 / 1.62 / 4.25 | 0.97 / 1.23 | 1.64 / 2.15 / 3.37 | 10498 |
| 250 | 4 | 23.88 / 24.48 / 24.48 | 0 | 0.88 / 1.52 / 3.57 | 0.85 / 1.34 | 1.01 / 1.89 / 2.36 | 5963 |
| 500 | 3 | 18.12 / 18.12 / 18.12 | 0 | 0.81 / 1.46 / 2.02 | 0.80 / 1.38 | 0.85 / 1.17 / 2.10 | 5250 |
| 1000 | 2 | 9.39 / 9.39 / 9.39 | 0 | 1.04 / 1.68 / 2.75 | 0.96 / 1.61 | 1.28 / 1.60 / 1.62 | 13235 |
| 2000 | 1 | 7.96 / 7.96 / 7.96 | 0 | 0.77 / 2.33 / 2.40 | 0.75 / 2.33 | 0.84 / 1.91 / 1.93 | 5276 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.3 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.40 / 2.15 / 3.54 | 1.34 / 1.95 | 2.40 / 3.74 / 3.89 | 10639 |
| 250 | 4 | 18.43 / 22.46 / 22.46 | 0 | 1.08 / 1.96 / 3.17 | 1.02 / 1.75 | 1.56 / 1.94 / 2.38 | 6057 |
| 500 | 3 | 18.49 / 18.49 / 18.49 | 0 | 1.09 / 1.93 / 3.83 | 1.06 / 1.84 | 1.45 / 1.81 / 1.92 | 5731 |
| 1000 | 2 | 10.31 / 10.31 / 10.31 | 0 | 1.17 / 2.46 / 3.47 | 1.14 / 2.39 | 1.22 / 1.73 / 1.78 | 6633 |
| 2000 | 1 | 7.62 / 7.62 / 7.62 | 0 | 0.88 / 2.24 / 2.57 | 0.84 / 2.18 | 1.07 / 1.83 / 2.00 | 5071 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.48 / 0.89 / 2.34 | 0.45 / 0.62 | 0.93 / 1.53 / 1.84 | 12038 |
| 250 | 4 | 8.53 / 10.21 / 10.21 | 0 | 0.41 / 0.74 / 1.71 | 0.39 / 0.63 | 0.51 / 0.70 / 0.89 | 6307 |
| 500 | 3 | 8.88 / 8.88 / 8.88 | 0 | 0.40 / 0.82 / 1.93 | 0.38 / 0.67 | 0.52 / 0.67 / 1.01 | 6154 |
| 1000 | 2 | 5.64 / 5.64 / 5.64 | 0 | 0.43 / 0.58 / 1.11 | 0.41 / 0.56 | 0.82 / 0.90 / 1.01 | 11989 |
| 2000 | 1 | 5.11 / 5.11 / 5.11 | 0 | 0.32 / 1.44 / 2.23 | 0.31 / 1.41 | 0.34 / 1.32 / 1.37 | 5059 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.70 / 1.54 / 3.68 | 0.63 / 1.31 | 1.40 / 3.00 / 3.42 | 10607 |
| 250 | 4 | 14.70 / 16.51 / 16.51 | 0 | 0.73 / 2.03 / 3.07 | 0.67 / 1.73 | 1.38 / 1.72 / 1.83 | 5694 |
| 500 | 3 | 12.34 / 12.34 / 12.34 | 0 | 0.73 / 1.85 / 4.12 | 0.65 / 1.61 | 0.95 / 1.37 / 1.83 | 5883 |
| 1000 | 2 | 7.31 / 7.31 / 7.31 | 0 | 0.82 / 1.99 / 2.92 | 0.76 / 1.77 | 2.92 / 3.47 / 3.47 | 13418 |
| 2000 | 1 | 5.54 / 5.54 / 5.54 | 0 | 0.58 / 2.13 / 3.50 | 0.54 / 2.06 | 1.72 / 2.13 / 2.18 | 5172 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.6 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.56 / 2.42 / 6.03 | 1.46 / 1.97 | 2.91 / 5.34 / 5.88 | 12776 |
| 250 | 4 | 28.94 / 30.13 / 30.13 | 0 | 1.40 / 2.54 / 4.26 | 1.32 / 2.23 | 1.55 / 2.25 / 3.63 | 5981 |
| 500 | 3 | 29.76 / 29.76 / 29.76 | 0 | 1.32 / 2.65 / 3.78 | 1.26 / 2.42 | 1.70 / 2.40 / 2.92 | 5884 |
| 1000 | 2 | 16.31 / 16.31 / 16.31 | 0 | 1.21 / 2.15 / 3.02 | 1.19 / 2.06 | 2.17 / 2.25 / 3.01 | 13254 |
| 2000 | 1 | 11.86 / 11.86 / 11.86 | 0 | 1.13 / 3.29 / 3.67 | 1.09 / 3.24 | 1.51 / 2.89 / 2.94 | 5273 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.71 / 1.32 / 54.63 | 0.00 / 15.62 | 1.26 / 2.39 / 2.62 | 7417 |
| 250 | 4 | 92.43 / 92.54 / 92.54 | 0 | 0.88 / 1.82 / 64.41 | 0.00 / 15.62 | 1.04 / 2.13 / 3.12 | 5905 |
| 500 | 3 | 89.44 / 89.44 / 89.44 | 0 | 0.82 / 1.58 / 63.57 | 0.00 / 15.62 | 1.01 / 1.45 / 1.49 | 6179 |
| 1000 | 2 | 72.69 / 72.69 / 72.69 | 0 | 0.85 / 1.28 / 61.94 | 0.00 / 15.62 | 2.25 / 2.88 / 3.40 | 13518 |
| 2000 | 1 | 68.12 / 68.12 / 68.12 | 0 | 0.60 / 2.26 / 55.33 | 0.00 / 15.62 | 0.74 / 1.35 / 1.97 | 5444 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 0.59 / 1.11 / 57.05 | 0.00 / 15.62 | 0.95 / 1.28 / 1.46 | 9106 |
| 250 | 4 | 81.31 / 81.36 / 81.36 | 0 | 0.70 / 1.29 / 57.17 | 0.00 / 15.62 | 0.85 / 1.28 / 1.50 | 6094 |
| 500 | 3 | 76.38 / 76.38 / 76.38 | 0 | 0.63 / 1.31 / 52.84 | 0.00 / 15.62 | 0.82 / 1.05 / 1.64 | 5349 |
| 1000 | 2 | 62.20 / 62.20 / 62.20 | 0 | 0.65 / 1.01 / 46.20 | 0.00 / 15.62 | 1.43 / 1.61 / 1.72 | 13358 |
| 2000 | 1 | 57.13 / 57.13 / 57.13 | 0 | 0.49 / 2.05 / 48.67 | 0.00 / 15.62 | 0.41 / 1.40 / 1.86 | 5026 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 1.05 / 3.70 / 88.85 | 0.85 / 1.83 | 2.12 / 5.36 / 8.86 | 9985 |
| 250 | 4 | 60.25 / 62.01 / 62.01 | 0 | 0.88 / 4.59 / 14.23 | 0.70 / 1.90 | 0.91 / 2.76 / 3.80 | 5111 |
| 500 | 3 | 44.76 / 44.76 / 44.76 | 0 | 0.87 / 5.28 / 16.98 | 0.67 / 1.94 | 2.97 / 11.20 / 14.64 | 5739 |
| 1000 | 2 | 22.41 / 22.41 / 22.41 | 0 | 1.69 / 17.58 / 27.67 | 1.10 / 3.09 | 16.03 / 24.49 / 39.16 | 6057 |
| 2000 | 1 | 37.88 / 37.88 / 37.88 | 0 | 0.99 / 3.51 / 10.64 | 0.88 / 3.47 | 1.05 / 2.88 / 3.68 | 5001 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5 | — | 0 | 3.17 / 12.93 / 87.52 | 1.97 / 2.73 | 2.94 / 8.86 / 10.40 | 12016 |
| 250 | 4 | 49.25 / 63.97 / 63.97 | 0 | 1.88 / 13.66 / 137.15 | 1.45 / 2.47 | 3.10 / 41.62 / 76.20 | 5478 |
| 500 | 3 | 51.07 / 51.07 / 51.07 | 0 | 1.94 / 24.84 / 128.57 | 1.51 / 2.86 | 11.35 / 72.09 / 126.44 | 5555 |
| 1000 | 2 | 36.85 / 36.85 / 36.85 | 0 | 3.08 / 24.49 / 126.30 | 2.05 / 3.27 | 2.90 / 56.72 / 100.27 | 13679 |
| 2000 | 1 | 35.17 / 35.17 / 35.17 | 0 | 1.69 / 29.55 / 49.51 | 1.37 / 4.33 | 2.43 / 42.40 / 69.01 | 5236 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.91 | 614.3 | 204.8 | 22.9 / 29.1 | 197.2 / 248.9 | 10.2 / 10.8 | 30.3 / 49.8 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.90 | 615.0 | 205.0 | 26.6 / 30.8 | 205.6 / 258.1 | 11.5 / 12.1 | 30.0 / 59.8 | 98 / 131 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 4.33 | 553.9 | 184.6 | 33.6 / 39.5 | 199.7 / 277.4 | 14.1 / 14.9 | 28.0 / 59.5 | 184 / 232 | 130 / 201 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.13 | 766.5 | 255.5 | 16.6 / 23.9 | 217.5 / 289.3 | 6.8 / 7.3 | 27.9 / 49.9 | 52 / 80 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.07 | 782.9 | 261.0 | 18.8 / 24.2 | 230.8 / 327.7 | 7.6 / 8.2 | 29.8 / 59.8 | 90 / 129 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.11 | 771.9 | 257.3 | 23.3 / 27.5 | 232.6 / 326.9 | 9.2 / 10.2 | 30.4 / 59.7 | 182 / 224 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.22 | 568.5 | 189.5 | 22.6 / 27.5 | 79.5 / 169.6 | 10.9 / 11.7 | 13.5 / 39.9 | 52 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 2.50 | 960.3 | 320.1 | 25.3 / 31.4 | 141.1 / 189.5 | 11.7 / 13.2 | 24.1 / 39.9 | 100 / 145 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 2.46 | 974.9 | 325.0 | 32.1 / 39.8 | 152.0 / 199.1 | 14.0 / 16.0 | 25.3 / 49.7 | 182 / 222 | 130 / 201 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 3.21 | 747.1 | 249.0 | 15.7 / 23.2 | 168.9 / 318.6 | 6.2 / 6.7 | 20.9 / 39.9 | 52 / 80 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 3.01 | 798.4 | 266.1 | 17.9 / 23.1 | 181.1 / 288.6 | 7.0 / 7.6 | 23.0 / 39.9 | 91 / 124 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 3.05 | 786.6 | 262.2 | 22.0 / 27.7 | 185.9 / 318.3 | 8.6 / 9.7 | 22.2 / 49.5 | 173 / 225 | 130 / 201 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.50 | 436.0 | 145.3 | 15.2 / 22.6 | 221.7 / 326.9 | 5.6 / 5.9 | 28.9 / 59.5 | 51 / 82 | 34 / 57 |
| 32 | 800 | 2400 | 800 | 0 | 5.36 | 447.6 | 149.2 | 17.8 / 23.8 | 227.2 / 328.9 | 6.3 / 6.8 | 29.5 / 59.4 | 89 / 125 | 66 / 105 |
| 64 | 800 | 2400 | 800 | 0 | 5.52 | 434.7 | 144.9 | 21.7 / 24.9 | 224.8 / 339.9 | 7.7 / 8.5 | 29.6 / 59.4 | 172 / 218 | 130 / 201 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 24.05 | 99.8 | 33.3 | 23.3 / 27.1 | 61.1 / 373.2 | 14.4 / 15.8 | 6.5 / 93.5 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 18.91 | 126.9 | 42.3 | 26.9 / 30.5 | 79.9 / 312.4 | 15.8 / 16.9 | 9.0 / 93.5 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 27.83 | 86.2 | 28.7 | 34.0 / 40.9 | 54.3 / 321.5 | 18.5 / 19.7 | 5.0 / 93.4 | — | — |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 18.51 | 129.7 | 43.2 | 23.1 / 26.4 | 57.6 / 249.2 | 14.8 / 16.2 | 10.2 / 108.6 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 16.23 | 147.9 | 49.3 | 27.2 / 32.0 | 64.5 / 186.8 | 16.0 / 17.1 | 11.3 / 109.7 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 15.40 | 155.9 | 52.0 | 34.2 / 43.2 | 73.7 / 233.1 | 19.9 / 21.4 | 12.1 / 109.1 | — | — |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 6.39 | 375.7 | 125.2 | 16.0 / 19.5 | 155.7 / 255.0 | 6.8 / 7.4 | 19.8 / 31.0 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 4.46 | 537.9 | 179.3 | 19.5 / 24.3 | 170.9 / 258.6 | 9.1 / 10.1 | 21.6 / 34.2 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 4.78 | 502.5 | 167.5 | 25.0 / 30.9 | 174.4 / 226.3 | 11.1 / 12.3 | 22.4 / 36.5 | — | — |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 11.40 | 210.5 | 70.2 | 13.3 / 15.3 | 149.4 / 290.3 | 5.9 / 6.4 | 24.7 / 55.9 | — | — |
| 32 | 800 | 2400 | 800 | 0 | 12.06 | 198.9 | 66.3 | 16.6 / 19.5 | 146.0 / 307.1 | 7.2 / 7.7 | 23.9 / 59.9 | — | — |
| 64 | 800 | 2400 | 800 | 0 | 11.22 | 213.9 | 71.3 | 21.9 / 26.5 | 161.3 / 356.6 | 9.5 / 10.4 | 26.0 / 55.3 | — | — |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
