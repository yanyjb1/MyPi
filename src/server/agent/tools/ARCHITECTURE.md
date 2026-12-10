# tools — architecture

## Dependency boundaries

1. This layer may be reached only through its own two contracts: one batch of calls in, one result per call out, and one table that names the tools a session may call.
2. It reaches storage through ports the loop answers, never by opening a database, a configuration file or a session row.
3. It may read the request half's call and message vocabulary, because a tool's definition and the context window are written in it; it may not reach the request half's stream, transport or decode.
4. It may not touch the loop's session state, its row writers or the front end. What it must have happen arrives as a value or a port; what it must record it describes.
5. A child's tool list is corrected once where the child is spawned, so this layer never re-checks a call against anything but the list it was handed.

## Internal roles

1. **The table** names every tool and is the only way the model learns one exists; a name outside it is refused before anything runs.
2. **The front door** is the one implementation of the batch contract: it gates, decodes, runs, stamps and measures, and it alone reports on the live line.
3. **A tool** is a function over the environment, answering one output; it declares its parameters and its one-line summary, and it never measures or trims itself.
4. **The environment** carries the session's handles: the workspace and its write lock, the stop signal, the session's tool list, the read stamps, and the ports. It is built once when a session is booked, and a tool that needs a port fails when it is absent.
5. **The audit** is the batch's one check: every written unit reaches the language that owns it, and each diagnostic lands once, under the answer whose lines it hit or on the last answer that can still take lines.

## Must stay in step

1. The environment and the front door: a new port is a field there and a trait in the contract, filled in one place.
2. A tool's parameter table and the decoder: one table feeds the schema the model reads and the values the tool receives.
3. The result's reason and the front door: any reason fails the call, and a cut call states it in the item it answered.
4. The audit's report lines and the answers they ride on: both land in the same footer, written once per batch.
5. The session's list and the roster: the list is the whole gate, and the child's correction happens only at spawn.
