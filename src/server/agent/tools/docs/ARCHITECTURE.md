# docs — architecture

What is here, what it holds, and who calls it; current state only.

## Files

- `mod.rs` — declares the tool and re-exports it.
- `tool.rs` — `docs`: the argument table, the skill lookup, the wiki lookup, and the summary line.

## What it talks to

- `tools/skill.rs` — the skill scan, one skill's body, and one sibling reference's body; this tool is the model's way in.
- The working directory's `docs/wiki/` — the wiki pages, read as files, never cached.
- **Who calls it**: the model, through `registry::TOOLS`; no other tool names it.

## Must stay in step

1. The `type` enum and the branches in `run`, because the choice table is what the model sees.
2. The wiki page name rule (`-` joined path segments) and the listing under `ALL`, since a name the listing prints has to be one this tool accepts.
3. The `:<relpath>` suffix on `name` and `skill::read`'s split: a bare id reads SKILL.md, a suffixed one reads a sibling reference.