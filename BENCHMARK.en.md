# MyPi Cross-Platform Benchmark

Generated each nightly by running `mypi --bench --quick` on the freshly built binaries; the first three-platform nightly replaces this with Linux / Windows / macOS columns, currently a Linux x86_64 local measurement.

| Metric | Linux x86_64 |
| --- | --- |
| Cold start (including server boot) | 36.44 ms |
| Warm start (attaching to running server) | 12.89 ms |
| Total HTTP requests / wall time | 3850 / 48.5s |
| Server RSS (avg / peak) | 32.8 / 58.9 MB |
| Per-process TUI RSS (avg / peak) | 10.9 / 24.3 MB |
| Session resume first-frame latency (p80 range) | 7.80 ~ 17.10 ms |
| History scroll frame time (p80 / p99 range) | 0.33 ~ 0.44 / 0.96 ~ 1.77 ms |
| Idle CPU (server / TUI) | 0.00% / 0.00% |

Run `mypi --bench --quick` on any machine to reproduce the numbers locally.
