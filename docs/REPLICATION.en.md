# Academic Citation & Replication Package Guide

[中文文档](REPLICATION.md)

MyPi uses rolling releases (versioned as `0.1.0+<short-commit>`). If you use the multi-agent orchestrator (`mypi conduct`) in a paper or research project, pin the exact revision and package your replication artifacts as outlined below.

## 1. Citation & Version Pinning

- Citation metadata lives in [CITATION.cff](../CITATION.cff) (GitHub displays a "Cite this repository" widget with BibTeX / APA snippets on the right sidebar).
- Because the main branch evolves continuously, always record the exact 7-character or full Git commit hash used in your runs (for example, `MyPi v0.1.0+a1b2c3d`).
- Archive the corresponding source snapshot or pin a tag. If you need prebuilt binaries, reuse the repository's existing [.github/workflows/release.yml](../.github/workflows/release.yml): push a `v*` tag (such as `v0.1.0-exp-202612`) on your fork, and GitHub Actions will build cross-platform binaries with `SHA256SUMS.txt` and publish them as a GitHub Release.

## 2. Recommended Replication Package Layout

```text
<experiment-name>/
├── README.md                  # Reproduction steps, environment notes, layout guide
├── MANIFEST.json              # Run metadata
├── <name>.orchestrator.yml    # Orchestration file (pinned seeds, concurrency, model IDs)
├── models.example.yml         # Model config template, including temperature and sampling (replace secrets with placeholders)
├── config.yaml                # Optional extra runtime configuration
├── judge/                     # Judge scripts and prompt snapshots (note Python version & deps)
├── analysis/                  # Scripts that produce tables, stats, and figures
├── data/                      # Raw outputs (checkpoint.json, events.jsonl, probes.jsonl, etc.)
└── dependency/
    ├── mypi-src-<hash>.tar.gz # Source tarball for the exact commit (includes Cargo.lock)
    ├── mypi-<platform>.tar.gz # Optional: prebuilt single binary from the Release, though building via GitHub Actions and publishing a tag is preferred.
    ├── SHA256SUMS.txt         # Checksums for archives and binaries
    └── cargo-vendor.tar.gz    # Optional: offline Rust deps (large; host on Zenodo/OSF)
```
