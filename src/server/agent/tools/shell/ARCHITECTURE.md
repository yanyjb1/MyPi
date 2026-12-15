# shell — architecture

## 1. Dependency boundaries

1. Reads the session through the tool contract only: the shell backend and its timeout, the aliases, and the workspace root that scopes deletions.
2. Reaches the platform for the shell program and its argument form, for spawning and signaling the process group, and for the registered stop action; it never spawns or signals a process itself.
3. Produces command-line coordinates through the shared language layer and rides them on the result's memo; it performs no staining of its own.
4. Writes aliases only through the effect returned with the result; the configuration layer is read-only from here.
5. Never opens the database, the configuration file or the loop.

## 2. Internal flow

1. Admission is the single path from raw text to a spawnable line, reused by any other caller so no command bypasses the gate: it expands aliases, rewrites stored-text references, then classifies; a blocked line never reaches the runner.
2. The classifier judges the final, fully expanded text: critical shapes block, high-risk ones warn, and an opt-in rule stays silent unless raised; when the session demands approval, a warning is offered to it before the line runs.
3. The segment scanner is the one shared definition of where a command begins, so admission and alias storage cannot disagree.
4. The runner owns one command line end to end: it registers the stop action after the spawn, streams both output streams as they become readable, folds carriage returns, and reports a deadline and an exit distinctly.
5. The running and naming entry points share one admission core; naming runs the classifier before it stores a command, so a blocked command is never stored and a warning is.
