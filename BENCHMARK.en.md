# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries, last updated 2026-12-16 (cd7be46).

| Metric | Linux x86_64 | Windows x86_64 | macOS arm64 |
| --- | --- | --- | --- |
| Cold start (including server boot) | 32.31 ms | 526.28 ms | 223.98 ms |
| Warm start (attaching to running server) | 9.80 ms | 86.95 ms | 36.92 ms |
| Total HTTP requests / wall time | 3850 / 40.3s | 3850 / 388.4s | 3850 / 49.6s |
| Server RSS (avg / peak) | 30.1 / 62.9 MB | 30.7 / 45.1 MB | 25.0 / 28.6 MB |
| Per-process TUI RSS (avg / peak) | 10.5 / 35.0 MB | 13.1 / 19.1 MB | 8.4 / 12.7 MB |
| Session resume first-frame latency (p80 range) | 8.33 ~ 17.91 ms | 70.55 ~ 147.31 ms | 24.92 ~ 50.23 ms |
| History scroll frame time (p80 / p99 range) | 0.48 ~ 0.89 / 0.89 ~ 4.65 ms | 0.53 ~ 6.82 / 2.27 ~ 36.20 ms | 0.69 ~ 1.84 / 3.94 ~ 30.22 ms |
| Idle CPU (server / TUI) | 0.00% / 0.00% | 0.00% / 0.00% | 0.00% / 0.00% |

Running `mypi --bench --quick` locally yields a set of performance numbers for the machine it runs on.
