# skill — architecture

What is here, what it holds, and who calls it; current state only.

## Files

- `mod.rs` — declares `store` and `tool` and re-exports the public surface.
- `store.rs` — skill root discovery, SKILL.md frontmatter parsing, body/reference reading, and prompt index formatting.
- `tool.rs` — `skill`: the argument table, the lookup, and the summary line.

## What it talks to

- `api::post::init`, `api::call::pools`, `api::subscribe::skill`, `tools::shell::runner` — read skill lists, bodies, and root env vars from `store`.
- Who calls the tool: the model, through `registry::TOOLS`; no other tool names it.

## Must stay in step

1. The `:<relpath>` suffix on `name` and `store::read`'s split: a bare id reads SKILL.md, a suffixed one reads a sibling reference.
2. The reference guide appended by `store::Skill::appendix` and the tool's name and `name` parameter.
