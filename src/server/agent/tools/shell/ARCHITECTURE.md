# shell — architecture

## 1. Dependency boundaries

1. Reads the session through the tool contract only: the shell backend and its timeout, the aliases, and the workspace root that scopes deletions.
2. Reaches the platform for the shell program and its argument form, for spawning and signaling the process group, and for the registered stop action; it never spawns or signals a process itself.
3. Produces command-line coordinates through the shared language layer and rides them on the result's memo; it performs no staining of its own.
4. Writes aliases only through the effect returned with the result; the configuration layer is read-only from here.
5. Never opens the database, the configuration file or the loop.

## 2. Internal flow

1. Admission is the single path from raw text to a spawnable line, reused by any other caller so no command bypasses the gate: it expands aliases, rewrites stored-text references, then classifies; a blocked line never reaches the runner.
2. The segment scanner — the separator set and the notion of a segment head — is the one shared definition of where a command begins, so admission and alias storage cannot disagree.
3. The classifier judges the final, fully expanded text and answers allow, warn or block; warnings ride on the output so the model sees what it just did.
4. The runner owns one command line end to end: it registers the stop action after the spawn, streams both output streams as they become readable, folds carriage returns, and reports exit and stop distinctly.
5. Both tools — running and naming — sit over the same admission-and-run core; naming additionally runs the same classifier before it stores a command.
