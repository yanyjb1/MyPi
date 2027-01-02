# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench` on the freshly built binaries, last updated 2027-01-02 (457a7c7).

Workload: 5 independent TUI processes connected concurrently to one local server across 5 milestones (500 / 750 / 1000 / 1500 / 2000 turns), totaling 5,750 HTTP requests; frames are measured one session at a time after all turns finish, on an idle machine with real terminal writes.

Notes: Cross-compiled targets (Android Termux, OpenHarmony, FreeBSD x86_64, Windows ARM64, Linux ARMv7 / RISC-V 64 / LoongArch64) are excluded because they do not run on native CI runners here. Windows wall time includes ~900 `shell` tool invocations spawning `pwsh.exe`; use per-request CPU cost and memory to compare MyPi's own overhead. Memory figures use native OS counters (RSS on Linux, PrivateUsage on Windows, phys_footprint on macOS) and are best compared within the same platform.

| Metric | Linux x86_64 | Linux x86_64 musl | Linux aarch64 | Linux aarch64 musl | Linux i686 musl | Windows x86_64 | Windows i686 | macOS arm64 | macOS x86_64 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Runner spec (cores / RAM) | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.6 GB | 4C / 15.3 GB | 4C / 16.0 GB | 4C / 16.0 GB | 3C / 7.0 GB | 4C / 14.0 GB |
| Cold start (including server boot) | 30.05 ms | 51.20 ms | 30.36 ms | 29.48 ms | 28.75 ms | 177.36 ms | 314.93 ms | 155.56 ms | 332.84 ms |
| Warm start (attaching to running server) | 9.26 ms | 9.97 ms | 9.54 ms | 8.80 ms | 7.86 ms | 72.42 ms | 97.87 ms | 44.80 ms | 43.33 ms |
| Turns wall / throughput (total bench wall) | 57.6s @ 100 req/s (total 69.7s) | 134.2s @ 43 req/s (total 154.1s) | 40.6s @ 142 req/s (total 53.7s) | 167.4s @ 34 req/s (total 183.1s) | 129.6s @ 44 req/s (total 145.9s) | 449.6s @ 13 req/s (total 468.1s) | 620.5s @ 9 req/s (total 642.5s) | 55.0s @ 105 req/s (total 68.1s) | 199.0s @ 29 req/s (total 235.1s) |
| Server CPU cost (1~5 sess range / est. @10s) | 19.86 ~ 25.96 ms / 0.26% | 50.08 ~ 77.43 ms / 0.72% | 15.44 ~ 16.81 ms / 0.18% | 61.14 ~ 106.38 ms / 0.95% | 54.36 ~ 80.93 ms / 0.76% | 40.96 ~ 58.48 ms / 0.56% | 65.04 ~ 99.78 ms / 0.95% | 16.12 ~ 19.78 ms / 0.19% | 56.08 ~ 84.30 ms / 0.80% |
| TUI CPU cost (ms/req / steady-60fps core share) | 6.00 ms / 2.65% | 10.26 ms / 4.40% | 5.50 ms / 2.56% | 6.78 ms / 3.34% | 7.45 ms / 4.15% | 9.95 ms / 2.61% | 14.07 ms / 4.08% | 4.63 ms / 2.14% | 18.78 ms / 8.41% |
| Server burst CPU (1~5 sess avg range / peak) | 132.6% ~ 289.4% / 324.1% | 184.0% ~ 327.2% / 367.1% | 127.0% ~ 272.4% / 294.5% | 220.0% ~ 352.0% / 394.4% | 223.1% ~ 355.5% / 379.5% | 32.4% ~ 85.4% / 192.9% | 38.7% ~ 104.9% / 240.2% | 117.6% ~ 213.0% / 247.6% | 128.0% ~ 244.0% / 351.1% |
| Per-process TUI burst CPU (avg / peak) | 11.1% / 44.9% | 7.9% / 69.6% | 13.6% / 49.9% | 3.6% / 35.0% | 5.6% / 40.0% | 2.7% / 41.0% | 2.8% / 44.0% | 7.9% / 35.1% | 10.4% / 58.8% |
| Server RSS (1~5 sess avg range / peak) | 26.4 ~ 39.1 / 55.8 MB | 19.1 ~ 34.7 / 51.9 MB | 25.0 ~ 37.9 / 54.3 MB | 18.0 ~ 31.8 / 45.4 MB | 17.8 ~ 32.2 / 49.3 MB | 22.7 ~ 28.8 / 35.7 MB | 20.6 ~ 28.5 / 36.6 MB | 32.1 ~ 33.4 / 37.4 MB | 31.0 ~ 35.2 / 40.2 MB |
| Server threads / FD peak | 29 / 44 | 34 / 44 | 31 / 45 | 32 / 43 | 33 / 44 | 53 / 208 | 51 / 232 | 27 / 170 | 29 / 170 |
| Per-process TUI RSS (avg / peak) | 11.6 / 20.2 MB | 8.0 / 16.2 MB | 10.3 / 18.2 MB | 7.4 / 15.4 MB | 7.0 / 14.7 MB | 6.7 / 17.2 MB | 6.8 / 17.2 MB | 11.4 / 22.6 MB | 10.8 / 23.6 MB |
| Idle CPU (server / TUI, ‰) | 0.08‰ / 0.09‰ | 0.05‰ / 0.51‰ | 0.08‰ / 0.75‰ | 0.06‰ / 0.64‰ | 0.10‰ / 0.73‰ | 0.08‰ / 0.05‰ | 0.06‰ / 0.07‰ | 0.33‰ / 0.10‰ | 0.16‰ / 0.11‰ |
| Session resume first-frame p80 (500~2000 turns) | 6.21 ~ 17.49 ms | 9.76 ~ 22.84 ms | 8.08 ~ 16.68 ms | 8.28 ~ 19.91 ms | 6.76 ~ 15.74 ms | 62.91 ~ 182.70 ms | 75.73 ~ 214.80 ms | 13.61 ~ 22.35 ms | 33.45 ~ 54.59 ms |
| Session resume frames >200ms | 0 / 39 | 0 / 39 | 0 / 39 | 0 / 39 | 0 / 39 | 2 / 39 | 4 / 39 | 0 / 39 | 0 / 39 |
| Isolated scroll p80 (real terminal writes) | 0.53 ms | 0.97 ms | 1.19 ms | 1.50 ms | 0.84 ms | 0.63 ms | 1.15 ms | 0.43 ms | 2.06 ms |
| Isolated scroll p99 (real terminal writes) | 1.75 ms | 6.50 ms | 2.94 ms | 5.09 ms | 2.91 ms | 2.61 ms | 3.82 ms | 1.85 ms | 6.83 ms |
| Concurrent scroll stress p80 / p99 / max (scheduler contention, not per-frame latency) | 1.49 / 6.14 / 11.05 ms | 2.71 / 14.22 / 30.22 ms | 1.24 / 6.19 / 20.86 ms | 1.19 / 5.95 / 15.44 ms | 3.01 / 11.94 / 22.43 ms | 1.72 / 88.51 / 309.06 ms | 2.33 / 59.90 / 340.51 ms | 1.14 / 20.85 / 192.75 ms | 3.07 / 147.38 / 275.52 ms |
| Live typing under stream p80 / p99 / max (1 focused session, CJK/undo/completion) | 0.93 / 3.87 / 8.44 ms (4954) | 2.00 / 5.93 / 14.66 ms (4968) | 0.86 / 3.33 / 12.32 ms (4893) | 1.19 / 3.84 / 18.87 ms (4935) | 1.45 / 4.75 / 9.09 ms (4931) | 0.91 / 2.08 / 468.19 ms (6183) | 1.37 / 3.29 / 449.04 ms (6196) | 0.59 / 9.38 / 115.43 ms (4933) | 2.40 / 25.37 / 106.80 ms (4914) |
| 3s zero-gap typing burst after 2000 turns p80 / p99 / max | 0.47 / 0.77 / 2.75 ms (7771) | 0.98 / 1.86 / 3.54 ms (3688) | 0.57 / 0.88 / 2.99 ms (6220) | 0.75 / 1.30 / 3.87 ms (4758) | 0.73 / 1.24 / 2.84 ms (4999) | 0.47 / 0.77 / 54.23 ms (7571) | 0.80 / 1.29 / 68.00 ms (4342) | 0.44 / 0.75 / 14.43 ms (8076) | 1.56 / 3.97 / 18.08 ms (2291) |
| Dynamic terminal resize after 2000 turns p80 / p99 / max (60x24~160x50) | 1.89 / 2.17 / 2.41 ms (5037 B/f) | 2.66 / 2.94 / 3.86 ms (5720 B/f) | 2.38 / 2.63 / 16.94 ms (5498 B/f) | 3.17 / 4.20 / 16.45 ms (7142 B/f) | 1.89 / 2.13 / 2.88 ms (5108 B/f) | 0.80 / 0.99 / 1.04 ms (8502 B/f) | 1.02 / 1.22 / 1.23 ms (9331 B/f) | 5.07 / 6.84 / 6.99 ms (5337 B/f) | 21.67 / 27.23 / 27.32 ms (7142 B/f) |

## Per-Stage Breakdown

<details>
<summary>Linux x86_64 per-stage breakdown (4C / 15.6 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 22.15 | 112.9 | 25.52 | 289.4 / 324.1 | 39.1 / 47.0 | 29 / 44 |
| 750 | 4 | 1000 | 9.38 | 106.6 | 25.96 | 274.7 / 319.2 | 35.5 / 42.3 | 24 / 39 |
| 1000 | 3 | 750 | 7.23 | 103.7 | 25.71 | 266.7 / 294.3 | 33.0 / 37.8 | 24 / 37 |
| 1500 | 2 | 1000 | 11.35 | 88.1 | 23.23 | 203.0 / 249.7 | 28.7 / 34.0 | 20 / 32 |
| 2000 | 1 | 500 | 7.48 | 66.8 | 19.86 | 132.6 / 159.8 | 26.4 / 38.5 | 14 / 30 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 15.25 / 29.67 / 29.67 | 0 | 0.52 / 1.22 / 2.80 | 0.51 / 1.05 | 1.98 / 3.28 / 3.79 | 8117 |
| 750 | 4 | 17.49 / 20.88 / 20.88 | 0 | 0.57 / 1.55 / 2.27 | 0.55 / 1.33 | 1.15 / 1.90 / 2.23 | 6030 |
| 1000 | 3 | 10.99 / 11.80 / 11.80 | 0 | 0.57 / 1.58 / 2.54 | 0.55 / 1.36 | 0.99 / 2.03 / 3.18 | 5962 |
| 1500 | 2 | 8.09 / 9.30 / 9.30 | 0 | 0.55 / 1.50 / 2.07 | 0.54 / 1.47 | 1.05 / 1.75 / 1.75 | 6655 |
| 2000 | 1 | 6.21 / 6.21 / 6.21 | 0 | 0.53 / 1.75 / 2.24 | 0.52 / 1.75 | 0.71 / 1.31 / 1.31 | 5962 |

</details>

<details>
<summary>Linux x86_64 musl per-stage breakdown (4C / 15.6 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 58.21 | 42.9 | 76.17 | 327.2 / 367.1 | 34.7 / 41.6 | 34 / 44 |
| 750 | 4 | 1000 | 23.75 | 42.1 | 77.43 | 324.1 / 359.1 | 28.7 / 34.3 | 27 / 39 |
| 1000 | 3 | 750 | 16.44 | 45.6 | 66.68 | 302.7 / 344.3 | 26.0 / 40.5 | 25 / 31 |
| 1500 | 2 | 1000 | 22.24 | 45.0 | 60.77 | 272.3 / 319.4 | 22.8 / 27.1 | 17 / 35 |
| 2000 | 1 | 500 | 13.52 | 37.0 | 50.08 | 184.0 / 244.6 | 19.1 / 26.3 | 14 / 30 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 20.33 / 23.93 / 23.93 | 0 | 0.80 / 2.78 / 8.28 | 0.78 / 2.63 | 5.75 / 7.90 / 8.70 | 7954 |
| 750 | 4 | 22.84 / 33.43 / 33.43 | 0 | 0.85 / 3.37 / 5.22 | 0.82 / 3.18 | 3.73 / 5.84 / 6.22 | 6088 |
| 1000 | 3 | 16.89 / 22.80 / 22.80 | 0 | 0.89 / 3.38 / 5.46 | 0.86 / 3.18 | 3.60 / 5.54 / 5.94 | 6029 |
| 1500 | 2 | 10.58 / 13.73 / 13.73 | 0 | 0.86 / 4.23 / 9.21 | 0.81 / 3.92 | 3.12 / 4.43 / 5.71 | 6422 |
| 2000 | 1 | 9.76 / 9.76 / 9.76 | 0 | 0.97 / 6.50 / 8.41 | 0.89 / 5.92 | 3.54 / 4.77 / 4.90 | 5631 |

</details>

<details>
<summary>Linux aarch64 per-stage breakdown (4C / 15.6 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 15.29 | 163.5 | 16.64 | 272.4 / 294.5 | 37.9 / 44.4 | 31 / 45 |
| 750 | 4 | 1000 | 6.36 | 157.1 | 16.78 | 260.0 / 279.6 | 34.3 / 42.5 | 27 / 40 |
| 1000 | 3 | 750 | 5.18 | 144.7 | 16.81 | 245.0 / 262.7 | 30.2 / 37.7 | 21 / 36 |
| 1500 | 2 | 1000 | 7.78 | 128.5 | 15.92 | 203.2 / 224.7 | 27.8 / 33.7 | 18 / 33 |
| 2000 | 1 | 500 | 6.01 | 83.2 | 15.44 | 127.0 / 144.9 | 25.0 / 29.2 | 14 / 30 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 12.19 / 15.35 / 15.35 | 0 | 0.44 / 1.23 / 2.78 | 0.42 / 1.05 | 1.74 / 2.94 / 3.12 | 8208 |
| 750 | 4 | 16.68 / 20.96 / 20.96 | 0 | 0.47 / 1.48 / 2.76 | 0.45 / 1.34 | 1.06 / 1.66 / 2.19 | 5894 |
| 1000 | 3 | 10.67 / 16.70 / 16.70 | 0 | 0.49 / 1.54 / 2.31 | 0.44 / 1.49 | 1.24 / 1.91 / 2.25 | 5923 |
| 1500 | 2 | 8.10 / 9.78 / 9.78 | 0 | 0.48 / 1.79 / 3.62 | 0.44 / 1.78 | 1.06 / 3.22 / 3.28 | 6677 |
| 2000 | 1 | 8.08 / 8.08 / 8.08 | 0 | 1.19 / 2.94 / 3.63 | 1.12 / 2.64 | 1.61 / 1.97 / 2.00 | 5956 |

</details>

<details>
<summary>Linux aarch64 musl per-stage breakdown (4C / 15.6 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 73.63 | 34.0 | 103.62 | 352.0 / 394.4 | 31.8 / 39.0 | 32 / 43 |
| 750 | 4 | 1000 | 31.19 | 32.1 | 106.38 | 340.3 / 389.1 | 26.7 / 31.2 | 27 / 40 |
| 1000 | 3 | 750 | 22.46 | 33.4 | 94.01 | 313.5 / 359.5 | 26.7 / 32.5 | 24 / 35 |
| 1500 | 2 | 1000 | 26.34 | 38.0 | 74.19 | 281.3 / 319.1 | 21.9 / 30.4 | 21 / 33 |
| 2000 | 1 | 500 | 13.80 | 36.2 | 61.14 | 220.0 / 264.7 | 18.0 / 21.9 | 14 / 30 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 19.91 / 31.60 / 31.60 | 0 | 0.66 / 2.51 / 8.49 | 0.58 / 2.38 | 4.57 / 7.33 / 8.06 | 7331 |
| 750 | 4 | 13.65 / 16.69 / 16.69 | 0 | 0.67 / 2.53 / 5.29 | 0.60 / 2.47 | 1.98 / 5.78 / 6.38 | 5995 |
| 1000 | 3 | 10.23 / 11.40 / 11.40 | 0 | 0.66 / 2.38 / 4.04 | 0.58 / 2.34 | 2.28 / 5.75 / 6.00 | 5993 |
| 1500 | 2 | 8.97 / 14.82 / 14.82 | 0 | 0.61 / 3.74 / 5.17 | 0.54 / 3.38 | 2.82 / 4.69 / 4.92 | 6364 |
| 2000 | 1 | 8.28 / 8.28 / 8.28 | 0 | 1.50 / 5.09 / 6.87 | 1.42 / 4.73 | 3.25 / 5.39 / 5.77 | 5834 |

</details>

<details>
<summary>Linux i686 musl per-stage breakdown (4C / 15.3 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 55.92 | 44.7 | 79.43 | 355.5 / 379.5 | 32.2 / 39.0 | 33 / 44 |
| 750 | 4 | 1000 | 23.05 | 43.4 | 80.93 | 351.0 / 379.5 | 25.4 / 28.9 | 28 / 38 |
| 1000 | 3 | 750 | 17.13 | 43.8 | 76.03 | 332.7 / 359.5 | 27.4 / 32.8 | 23 / 36 |
| 1500 | 2 | 1000 | 21.39 | 46.8 | 63.22 | 294.6 / 329.6 | 21.1 / 25.0 | 17 / 32 |
| 2000 | 1 | 500 | 12.08 | 41.4 | 54.36 | 223.1 / 284.7 | 17.8 / 25.7 | 15 / 29 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 15.74 / 21.41 / 21.41 | 0 | 0.78 / 1.82 / 4.11 | 0.78 / 1.71 | 2.78 / 4.09 / 4.49 | 7654 |
| 750 | 4 | 15.37 / 26.61 / 26.61 | 0 | 0.84 / 2.10 / 2.97 | 0.83 / 2.01 | 1.48 / 3.35 / 3.49 | 5981 |
| 1000 | 3 | 11.00 / 13.61 / 13.61 | 0 | 0.87 / 2.13 / 3.31 | 0.85 / 2.10 | 1.92 / 2.88 / 3.89 | 5896 |
| 1500 | 2 | 8.39 / 17.04 / 17.04 | 0 | 0.87 / 2.36 / 4.92 | 0.85 / 2.22 | 2.30 / 3.39 / 3.85 | 6412 |
| 2000 | 1 | 6.76 / 6.76 / 6.76 | 0 | 0.84 / 2.91 / 3.55 | 0.82 / 2.92 | 1.62 / 2.67 / 2.89 | 5135 |

</details>

<details>
<summary>Windows x86_64 per-stage breakdown (4C / 16.0 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 168.25 | 14.9 | 57.67 | 85.4 / 192.9 | 28.6 / 34.3 | 53 / 208 |
| 750 | 4 | 1000 | 86.59 | 11.5 | 58.48 | 67.2 / 169.3 | 27.2 / 29.7 | 40 / 202 |
| 1000 | 3 | 750 | 51.40 | 14.6 | 56.09 | 81.8 / 188.5 | 28.8 / 32.7 | 34 / 190 |
| 1500 | 2 | 1000 | 79.88 | 12.5 | 48.74 | 61.2 / 153.7 | 26.7 / 29.0 | 26 / 176 |
| 2000 | 1 | 500 | 63.52 | 7.9 | 40.96 | 32.4 / 121.4 | 22.7 / 27.9 | 18 / 160 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 182.70 / 279.14 / 279.14 | 2 | 0.54 / 1.52 / 73.25 | 0.53 / 1.39 | 1.27 / 2.41 / 6.08 | 5947 |
| 750 | 4 | 102.50 / 114.53 / 114.53 | 0 | 0.49 / 1.43 / 61.65 | 0.49 / 1.41 | 0.82 / 1.45 / 2.12 | 5341 |
| 1000 | 3 | 87.38 / 92.50 / 92.50 | 0 | 0.51 / 1.49 / 59.59 | 0.51 / 1.47 | 1.11 / 3.37 / 4.68 | 4879 |
| 1500 | 2 | 77.04 / 86.51 / 86.51 | 0 | 0.51 / 1.78 / 60.98 | 0.51 / 1.63 | 1.15 / 1.69 / 1.93 | 4962 |
| 2000 | 1 | 62.91 / 62.91 / 62.91 | 0 | 0.63 / 2.61 / 55.40 | 0.60 / 2.59 | 1.26 / 2.53 / 2.60 | 5801 |

</details>

<details>
<summary>Windows i686 per-stage breakdown (4C / 16.0 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 258.50 | 9.7 | 99.78 | 96.9 / 240.2 | 28.5 / 33.2 | 51 / 232 |
| 750 | 4 | 1000 | 94.15 | 10.6 | 98.88 | 104.9 / 202.9 | 26.9 / 31.1 | 42 / 222 |
| 1000 | 3 | 750 | 72.45 | 10.4 | 93.00 | 96.5 / 225.6 | 27.4 / 33.8 | 34 / 207 |
| 1500 | 2 | 1000 | 111.18 | 9.0 | 80.19 | 72.3 / 193.9 | 24.7 / 28.5 | 24 / 195 |
| 2000 | 1 | 500 | 84.21 | 5.9 | 65.04 | 38.7 / 130.9 | 20.6 / 26.7 | 17 / 180 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 214.80 / 371.96 / 371.96 | 3 | 0.82 / 2.26 / 77.02 | 0.82 / 2.12 | 1.15 / 1.89 / 2.75 | 5841 |
| 750 | 4 | 181.69 / 236.96 / 236.96 | 1 | 0.77 / 2.10 / 78.82 | 0.76 / 2.09 | 1.32 / 2.32 / 3.31 | 5948 |
| 1000 | 3 | 117.85 / 127.97 / 127.97 | 0 | 0.82 / 2.27 / 74.81 | 0.82 / 2.24 | 1.14 / 2.17 / 2.31 | 4712 |
| 1500 | 2 | 94.62 / 101.84 / 101.84 | 0 | 0.88 / 2.46 / 73.36 | 0.87 / 2.42 | 1.68 / 2.71 / 3.04 | 5063 |
| 2000 | 1 | 75.73 / 75.73 / 75.73 | 0 | 1.15 / 3.82 / 69.43 | 1.12 / 3.50 | 1.82 / 3.07 / 3.09 | 5863 |

</details>

<details>
<summary>macOS arm64 per-stage breakdown (3C / 7.0 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 23.69 | 105.5 | 19.78 | 210.3 / 247.6 | 33.4 / 37.3 | 27 / 170 |
| 750 | 4 | 1000 | 8.21 | 121.9 | 17.60 | 213.0 / 241.5 | 32.2 / 32.3 | 24 / 170 |
| 1000 | 3 | 750 | 6.70 | 111.9 | 17.95 | 199.2 / 236.1 | 32.1 / 32.2 | 19 / 170 |
| 1500 | 2 | 1000 | 9.54 | 104.8 | 17.16 | 182.2 / 207.7 | 32.1 / 32.3 | 18 / 170 |
| 2000 | 1 | 500 | 6.84 | 73.1 | 16.12 | 117.6 / 128.4 | 32.1 / 32.2 | 15 / 170 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 18.55 / 18.86 / 18.86 | 0 | 0.46 / 1.19 / 9.86 | 0.40 / 0.94 | 1.57 / 3.47 / 4.46 | 8022 |
| 750 | 4 | 22.14 / 31.33 / 31.33 | 0 | 0.42 / 1.17 / 7.89 | 0.38 / 1.07 | 0.79 / 1.86 / 2.01 | 6038 |
| 1000 | 3 | 22.35 / 36.11 / 36.11 | 0 | 0.50 / 1.83 / 11.37 | 0.39 / 1.12 | 0.76 / 2.17 / 2.92 | 5244 |
| 1500 | 2 | 18.91 / 19.52 / 19.52 | 0 | 0.57 / 1.93 / 8.22 | 0.53 / 1.69 | 0.83 / 2.16 / 2.24 | 6278 |
| 2000 | 1 | 13.61 / 13.61 / 13.61 | 0 | 0.43 / 1.85 / 6.45 | 0.40 / 1.69 | 0.64 / 1.10 / 1.19 | 5783 |

</details>

<details>
<summary>macOS x86_64 per-stage breakdown (4C / 14.0 GB)</summary>

Server per-stage breakdown (turn window only, excluding idle scroll)

| Milestone | Sessions | Reqs | Wall s | req/s | CPU ms/req | Srv CPU avg/peak % | Srv RSS avg/peak MB | Srv thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 2500 | 86.83 | 28.8 | 84.30 | 244.0 / 351.1 | 31.0 / 36.3 | 29 / 170 |
| 750 | 4 | 1000 | 32.14 | 31.1 | 76.35 | 237.3 / 334.9 | 34.7 / 36.5 | 24 / 170 |
| 1000 | 3 | 750 | 25.58 | 29.3 | 77.05 | 226.2 / 323.7 | 35.2 / 35.4 | 23 / 170 |
| 1500 | 2 | 1000 | 32.52 | 30.7 | 65.93 | 202.5 / 254.6 | 34.7 / 35.2 | 18 / 170 |
| 2000 | 1 | 500 | 21.94 | 22.8 | 56.08 | 128.0 / 187.2 | 34.7 / 34.8 | 15 / 170 |

TUI per-stage breakdown (isolated single-session pass)

| Milestone | Sessions | Resume 1st p80 / p99 / max (ms) | >200ms | Isolated scroll wall p80 / p99 / max (ms) | Scroll CPU p80 / p99 (ms) | Reflow p80 / p99 / max (ms) | Bytes/frame |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 500 | 5 | 54.59 / 64.60 / 64.60 | 0 | 2.65 / 6.65 / 26.85 | 1.86 / 3.60 | 6.24 / 9.31 / 10.45 | 8338 |
| 750 | 4 | 53.09 / 87.03 / 87.03 | 0 | 2.19 / 6.34 / 28.46 | 1.65 / 4.22 | 3.62 / 5.42 / 5.85 | 5444 |
| 1000 | 3 | 48.61 / 64.02 / 64.02 | 0 | 2.03 / 5.13 / 23.18 | 1.58 / 4.18 | 3.36 / 6.25 / 7.50 | 5318 |
| 1500 | 2 | 33.45 / 36.05 / 36.05 | 0 | 2.56 / 7.36 / 19.03 | 2.01 / 4.96 | 4.88 / 7.10 / 7.90 | 6946 |
| 2000 | 1 | 48.10 / 48.10 / 48.10 | 0 | 2.06 / 6.83 / 20.01 | 1.68 / 6.31 | 4.71 / 6.30 / 7.64 | 5545 |

</details>

## Orchestra Benchmark (Isolated Subprocesses)

<details>
<summary>Linux x86_64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 11.83 | 202.9 | 67.6 | 24.9 / 32.0 | 80.4 / 209.1 | 16.5 / 18.4 | 15.2 / 49.8 | 51 / 75 | 37 / 60 |
| 32 | 800 | 2400 | 800 | 0 | 14.76 | 162.6 | 54.2 | 28.9 / 32.2 | 65.9 / 199.3 | 19.3 / 22.3 | 12.8 / 59.7 | 97 / 123 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 15.89 | 151.0 | 50.3 | 38.3 / 44.1 | 63.2 / 257.5 | 22.5 / 27.4 | 12.3 / 59.7 | 190 / 221 | 133 / 203 |

</details>

<details>
<summary>Linux x86_64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.92 | 269.1 | 89.7 | 18.8 / 27.3 | 245.9 / 317.7 | 9.3 / 9.7 | 43.5 / 69.6 | 51 / 78 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 8.21 | 292.5 | 97.5 | 21.8 / 27.8 | 244.1 / 326.0 | 10.2 / 10.7 | 47.1 / 79.5 | 97 / 141 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 8.00 | 299.9 | 100.0 | 27.3 / 32.3 | 244.9 / 352.6 | 12.0 / 12.9 | 49.7 / 118.8 | 183 / 220 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.69 | 511.6 | 170.5 | 23.7 / 30.6 | 181.6 / 226.0 | 15.2 / 17.7 | 40.6 / 59.5 | 50 / 72 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 4.47 | 537.1 | 179.0 | 27.8 / 32.6 | 193.6 / 248.7 | 17.7 / 21.8 | 44.3 / 68.8 | 97 / 123 | 69 / 108 |
| 64 | 800 | 2400 | 800 | 0 | 4.55 | 527.4 | 175.8 | 34.8 / 45.8 | 202.5 / 248.4 | 21.4 / 26.4 | 44.3 / 69.4 | 188 / 217 | 133 / 203 |

</details>

<details>
<summary>Linux aarch64 musl orchestra tiers (4C / 15.6 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 8.03 | 299.0 | 99.7 | 17.6 / 26.1 | 234.6 / 278.3 | 8.7 / 9.1 | 36.6 / 69.7 | 52 / 81 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 7.44 | 322.7 | 107.6 | 21.2 / 27.0 | 238.0 / 278.9 | 9.6 / 10.1 | 39.0 / 69.7 | 95 / 133 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 7.35 | 326.7 | 108.9 | 26.8 / 32.3 | 238.7 / 308.3 | 11.2 / 12.0 | 39.0 / 89.4 | 189 / 223 | 133 / 203 |

</details>

<details>
<summary>Linux i686 musl orchestra tiers (4C / 15.3 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 5.28 | 454.8 | 151.6 | 17.2 / 25.8 | 266.0 / 299.1 | 7.4 / 7.8 | 33.3 / 49.8 | 51 / 79 | 37 / 59 |
| 32 | 800 | 2400 | 800 | 0 | 5.24 | 457.9 | 152.6 | 20.3 / 26.3 | 263.1 / 319.1 | 8.2 / 8.7 | 33.8 / 49.8 | 98 / 124 | 69 / 107 |
| 64 | 800 | 2400 | 800 | 0 | 5.15 | 466.3 | 155.4 | 24.6 / 30.4 | 261.7 / 314.1 | 9.6 / 10.4 | 35.2 / 69.6 | 179 / 230 | 133 / 203 |

</details>

<details>
<summary>Windows x86_64 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 22.83 | 105.1 | 35.0 | 18.5 / 20.9 | 76.0 / 266.5 | 10.9 / 12.0 | 10.6 / 98.1 | 58 / 306 | 40 / 248 |
| 32 | 800 | 2400 | 800 | 0 | 16.92 | 141.9 | 47.3 | 24.2 / 29.0 | 100.2 / 294.0 | 13.0 / 14.1 | 13.7 / 100.1 | 106 / 467 | 72 / 392 |
| 64 | 800 | 2400 | 800 | 0 | 15.83 | 151.6 | 50.5 | 34.4 / 42.4 | 112.1 / 331.1 | 17.6 / 19.6 | 14.9 / 98.4 | 208 / 795 | 136 / 680 |

</details>

<details>
<summary>Windows i686 orchestra tiers (4C / 16.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 23.99 | 100.0 | 33.3 | 19.2 / 22.6 | 111.6 / 392.7 | 11.0 / 12.2 | 19.1 / 101.9 | 62 / 324 | 40 / 267 |
| 32 | 800 | 2400 | 800 | 0 | 21.60 | 111.1 | 37.0 | 25.6 / 31.7 | 123.5 / 416.7 | 14.8 / 16.4 | 21.4 / 100.9 | 109 / 495 | 72 / 411 |
| 64 | 800 | 2400 | 800 | 0 | 22.24 | 107.9 | 36.0 | 39.4 / 48.9 | 120.8 / 686.5 | 21.9 / 24.0 | 21.2 / 100.5 | 208 / 811 | 136 / 699 |

</details>

<details>
<summary>macOS arm64 orchestra tiers (3C / 7.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 4.39 | 546.4 | 182.1 | 15.5 / 17.3 | 151.5 / 183.5 | 8.5 / 9.2 | 26.6 / 37.4 | 52 / 170 | 37 / 170 |
| 32 | 800 | 2400 | 800 | 0 | 4.20 | 571.7 | 190.6 | 18.3 / 21.8 | 170.8 / 213.0 | 10.0 / 11.2 | 30.0 / 40.4 | 100 / 170 | 69 / 170 |
| 64 | 800 | 2400 | 800 | 0 | 4.47 | 536.6 | 178.9 | 24.5 / 29.9 | 172.3 / 199.8 | 12.6 / 14.0 | 29.5 / 41.9 | 189 / 320 | 133 / 320 |

</details>

<details>
<summary>macOS x86_64 orchestra tiers (4C / 14.0 GB)</summary>

| Tier | Roles | Turns | Probes | Fails | Wall s | turn/s | probe/s | Srv RSS avg/peak MB | Srv CPU avg/peak % | Orch RSS avg/peak MB | Orch CPU avg/peak % | Srv thr/fd | Orch thr/fd |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 800 | 2400 | 800 | 0 | 18.59 | 129.1 | 43.0 | 14.6 / 16.2 | 178.1 / 331.1 | 8.3 / 9.0 | 34.1 / 58.2 | 52 / 170 | 37 / 170 |
| 32 | 800 | 2400 | 800 | 0 | 17.42 | 137.8 | 45.9 | 17.1 / 19.7 | 196.7 / 347.3 | 8.6 / 9.4 | 38.0 / 72.0 | 100 / 170 | 69 / 170 |
| 64 | 800 | 2400 | 800 | 0 | 17.19 | 139.6 | 46.5 | 24.5 / 28.6 | 195.7 / 347.5 | 11.1 / 12.0 | 39.3 / 78.4 | 196 / 320 | 133 / 320 |

</details>

Run `mypi --bench` locally for the baseline TUI + orchestra suite, or `--bench tui` / `--bench orch` separately with optional `--rate <n>`.
