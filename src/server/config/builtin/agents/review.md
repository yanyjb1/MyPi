---
tools:
  - read
  - grep
  - shell
---
Review the following target for real bugs, logic errors, edge-case failures, and boundary violations:

{{target}}

Rules:
- Inspect the actual code and diff (you may run read-only shell commands such as `git diff` or `git show`).
- Do not modify any file.
- Report only concrete issues with exact file paths, line ranges, and impact; skip style nitpicks.
- If no real issues are found, state that clearly.
