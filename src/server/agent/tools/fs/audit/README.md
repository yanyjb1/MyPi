# audit

The batch's end: once every write call of a batch has landed, this module runs one static check per touched unit, runs targeted tests where declared, attaches diagnostics back to the calls whose lines caused them, and records a queued commit only if the check passed.

## 1. Design intent

1. One batch checks once: diagnostics are collected per unit after the last write rather than after every individual call, so a batch pays one check cost and sees consistent cross-call errors.
2. Diagnostics land where the model expects them: a fault on a changed line hangs under that edit's own answer, a whole-file rewrite receives seam context, and anything outside edited lines goes into the unit's report on the last written answer.
3. A commit waits for a clean check and refuses dirty or ignored files before laying them out, so neither broken code nor unrequested formatting leaks into the workspace or history.

## 2. Boundaries

1. It owns only the batch's audit shells and any queued commit message; it owns no file snapshot, patch translation, or receipt formatting.
2. It runs external checkers, tests, and git commands through the language registry and git helpers, respecting the turn's stop signal.
3. It never commits a file that was not tracked by the session's write ledger or that was already dirty outside the session's changes.
