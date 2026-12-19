# shell — architecture

## 1. Dependency boundaries

1. Reads the session through the tool contract only: the shell backend and its timeout, the aliases, and the workspace root that scopes deletions.
2. Reaches the platform for the shell program and its argument form, for spawning and signaling the process group, and for the registered stop action; it never spawns or signals a process itself.
3. Produces command-line coordinates through the shared language layer and rides them on the result's memo; it performs no staining of its own.
4. Writes aliases only through the effect returned with the result; the configuration layer is read-only from here.
5. Never opens the database, the configuration file or the loop.

## 2. Internal flow

1. Admission is the single path from raw text to a spawnable line, reused by any other caller so no command bypasses the gate: it expands aliases, rewrites stored-text references, then classifies; a blocked line never reaches the runner.
2. A command is first normalized into one fixed-column reading — wrapper, verb, sub-verb, flags, values, operand pairs, positionals, redirects and tail — and every rule question is asked against that reading alone, so a rule never re-parses text and two rules can never read one command two ways.
3. The rule table is the classifier's whole knowledge of destructive shapes, one compiled-in table per dialect; the driver walks its rows over the whole line and over each normalized segment, and a row's default action yields to the session's policy layer, whose block, warn and allow lists layer so a broader allow never loosens a narrower block.
4. A verb no row names falls through to the table's engine conventions, which also carry the wrapper, read-only, download and risky-argument vocabulary the driver and the naming path lean on; because a convention is data, a new wrapper, sink or risky signal touches no code.
5. A warning the session demands approval for is offered to it before the line runs; otherwise the warning rides the result, and the segment scanner stays the one shared definition of where a command begins, while the runner owns one command line end to end, registering the stop action after the spawn and streaming both output streams as they become readable, so naming runs the same admission core and a blocked command is never stored.
