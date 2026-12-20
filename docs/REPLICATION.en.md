# Academic Citation & Replication Package Guide

[中文文档](REPLICATION.md)

MyPi uses rolling releases (versioned as `0.1.0+<short-commit>`). If you use the multi-agent orchestrator (`mypi conduct`) in a paper or research project, please pin the exact revision and package your replication artifacts as outlined below.

## 1. Citation & Version Pinning

- Citation metadata lives in [CITATION.cff](../CITATION.cff) (GitHub displays a "Cite this repository" widget with BibTeX / APA snippets on the right sidebar).
- Because the main branch evolves continuously, always record the exact 7-character or full Git commit hash used in your runs (for example, `MyPi v0.1.0+a1b2c3d`).
- Archive the corresponding source snapshot or pin a tag. If you need prebuilt binaries, reuse the repository's existing [.github/workflows/release.yml](../.github/workflows/release.yml): push a `v*` tag (such as `v0.1.0-exp-202612`) on your fork, and GitHub Actions will build cross-platform binaries with `SHA256SUMS.txt` and publish them as a GitHub Release.

## 2. Recommended Replication Package Layout

```text
<experiment-name>/
├── README.md                  # Reproduction steps, environment notes, layout guide
├── MANIFEST.json              # Run metadata (see Section 3)
├── <name>.orchestrator.yml    # Orchestration file (pinned seeds, concurrency, model IDs)
├── models.example.yml         # Model config template (replace secrets with ${ENV_VAR})
├── config.yaml                # Optional extra runtime configuration
├── judge/                     # Judge scripts and prompt snapshots (note Python version & deps)
├── analysis/                  # Scripts that produce tables, stats, and figures
├── data/                      # Raw outputs (checkpoint.json, events.jsonl, probes.jsonl, etc.)
└── dependency/
    ├── mypi-src-<hash>.tar.gz # Source tarball for the exact commit (includes Cargo.lock)
    ├── mypi-<platform>.tar.gz # Optional: prebuilt single binary from the Release
    ├── SHA256SUMS.txt         # Checksums for archives and binaries
    └── cargo-vendor.tar.gz    # Optional: offline Rust deps (large; host on Zenodo/OSF)
```

## 3. Recommended Fields in MANIFEST.json

Hosted LLM APIs can change silently over time. Recording the metadata below helps readers distinguish reproducing the code/pipeline from re-running live model outputs:

- `mypi_version`: e.g. `0.1.0+a1b2c3d`
- `mypi_commit`: full Git commit hash
- `python_version`: Python version used by judge and analysis scripts (explicitly note `stdlib-only` if no third-party packages are required)
- `models`: exact model IDs, providers, reasoning effort, and sampling settings
- `seeds`: full list of random seeds used in the experiment
- `run_window`: start/end timestamps (UTC or with explicit timezone)
- `notes`: any environment variables or caveats affecting the run

## 4. Pre-Packaging Checklist

- Never include a real `models.yml` or any API key; ship only `models.example.yml` with `${ENV_VAR}` placeholders.
- Inspect `data/` logs and `README.md` to ensure no private tokens, internal endpoints, or unrelated local paths are exposed.
- Keeping `Cargo.lock` inside the source archive is sufficient for reproducible online builds; add `cargo vendor` only when offline archival is required.
- Generate `SHA256SUMS.txt` for everything placed under `dependency/`.
