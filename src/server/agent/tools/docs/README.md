# docs

Read one skill's body, or a project wiki page, without putting either into the session's prompt.

## 1. Design / Schema

- `type` — `skill` or `wiki`.
- `name` — a scoped skill name for `skill`, optionally with a `:<relpath>` suffix to read one reference document beside SKILL.md; a wiki page name, or `ALL` to list every page, for `wiki`.

`skill` answers the named skill's SKILL.md with the frontmatter stripped, followed by a guide to the skill's sibling reference documents (each read here by `<id>:<relpath>`) and its scripts (run through `shell` by the skill's root env var). A skill's name carries its scope, `project:<name>` or `global:<name>`, and that full spelling is the only one this tool accepts. Skills are folders holding one `SKILL.md` whose frontmatter names the skill. Project skills are read from `.mypi/skills` then `.agents/skills` under the working directory; global skills from the platform config directory's `skills` then `~/.agents/skills`. The first name wins inside its own scope, and the two scopes never shadow each other, so the same name may exist twice, once on each side.

`wiki` answers `docs/wiki/` under the working directory. A page's name is its path with the segments joined by `-`, so `tools/browser.md` is `tools-browser`, and `ALL` answers one name per line.

## 2. Design intent

- A session's prompt carries only names and descriptions, so a body is read when the model asks for it, and a long skill costs nothing until used.
- One tool serves both sources because the model asks the same question of both: what does this name hold.

## 3. Unresolved

- A page whose own name spells out another page's path cannot be told apart from it, since both join to the same name.

## 4. Config fields

- `config.server.agent.skillAutoInjection` — whether a new session's system prompt carries the skill names and descriptions; the prompt is built in `api::post::init`.