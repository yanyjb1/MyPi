# skill

Read one skill's body or one of its sibling reference documents, without putting the body into the session's prompt.

## 1. Design / Schema

- `name` — a scoped skill name (`project:<name>` or `global:<name>`), optionally with a `:<relpath>` suffix to read one reference document beside SKILL.md.

The tool answers the named skill's SKILL.md with the frontmatter stripped, followed by a guide to the skill's sibling reference documents (each read here by `<id>:<relpath>`) and its scripts (run through `shell` by the skill's root env var). A skill's name carries its scope, `project:<name>` or `global:<name>`, and that full spelling is the only one this tool accepts. Skills are folders holding one `SKILL.md` whose frontmatter names the skill. Project skills are read from `.mypi/skills` then `.agents/skills` under the working directory; global skills from the platform config directory's `skills` then `~/.agents/skills`. The first name wins inside its own scope, and the two scopes never shadow each other, so the same name may exist twice, once on each side.

## 2. Design intent

- A session's prompt carries only names and descriptions, so a body is read when the model asks for it, and a long skill costs nothing until used.

## 3. Config fields

- `config.server.agent.skillAutoInjection` — whether a new session's system prompt carries the skill names and descriptions; the prompt is built in `api::post::init`.
