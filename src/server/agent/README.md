# agent

The agent domain runs one assistant session: it keeps the stored history, drives turns, and reaches one model host on the session's behalf. It does not serve clients directly and holds no storage of its own beyond what the loop drives.

## 1. Design intent

1. **Dependency flows one way.** The loop drives the request half and the tool table; neither of those two drives the other, and neither drives the loop.
2. **State has one home.** The request half owns the wire to the model host, the tool table is a pure function table, and the loop owns everything stateful, so no two parts fight over who remembers what.
3. **Isolation keeps change cheap.** Each part can be replaced without teaching the others its wire format, its tool shapes or its rows.

## 2. Deliberate non-goals and known limits

1. The agent domain does not run its own transport surface or serve clients; that sits above it.
2. Nothing here reaches the outside world except through the one model host the request half talks to and the tools the loop runs.
3. The request half and the tool table never collaborate on their own; a turn's coordination is always the loop's.
