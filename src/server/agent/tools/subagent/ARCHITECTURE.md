# subagent — architecture

## Internal roles

1. The spawn tool resolves a template, fills its variables, allocates an answer name, and emits one child description per item; it spawns nothing itself.
2. The finish tool bounds a child to a single draft — write, edit, read — and, on submit, writes the answer file and ends the child.
3. Template resolution finds, parses, and renders a template, and refuses tools the parent lacks or a `task` entry.
4. Answer allocation hands out the first free name, taken against the disk and against the names one spawn call has already handed out.

## Dependency boundaries

1. Allowed: the tool contract — the model roster, the child effect that describes a session, and the tool spec.
2. Allowed: from inside a child, that child's draft and its answer file.
3. Forbidden: this region never creates a session, writes a session row, runs a child, or touches storage and streams; it only describes the child.
4. Forbidden: a child never holds the spawn tool; a main session never receives the finish tool.

## Control flow

1. A spawn call resolves each template, fills its variables, allocates an answer name, and emits one child description per item; one item's failure does not stop the rest.
2. The session host consumes those descriptions into running sessions; each child's corrected tool list and answer path travel with its description.
3. Inside a child, the finish tool edits its draft and, on submit, writes the answer file through answer allocation.
