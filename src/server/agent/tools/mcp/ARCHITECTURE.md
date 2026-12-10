# mcp — architecture

## Dependency boundaries

1. It is reached from above only through the tool contract: an environment carrying the session's position, the stop signal and the bridge port, and one output per call.
2. It leans on the platform's process-group and stop primitives to end a server, and on the workspace for the session's current position; it never decides that position itself.
3. It must not reach the loop's session state, storage or the front end; the global config path and the session's cwd both arrive from above.
4. No transport or JSON-RPC vocabulary crosses the bridge seam in either direction; above it only the abstract operations and their value types exist.

## Internal roles

1. **The tool** decodes arguments, drives one or more calls in order, and renders the answer; it holds no transport knowledge, and one item's failure never stops the ones after it.
2. **The bridge** is the seam: it names the operations above the transport — browsing servers and tools, running a tool, rescanning for a changed position, and shutting down — and the value types they exchange.
3. **The synchronous backend** keeps, per session, a table resolved for the current position and one lazy stdio server per configured name; a rescan that finds a changed table or position drops them all, an unchanged one is a no-op.
4. **A stdio server** is one child process in its own process group: it owns the JSON-RPC exchange and a per-call deadline, fails every waiting call when the process dies, and restarts on the next use.
5. **The stop path** kills by the server's process tree rather than its lock, so a stop can end a wait the call is holding while that call still holds the lock.
