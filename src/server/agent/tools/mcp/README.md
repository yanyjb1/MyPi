# mcp

One static tool that lets the model browse and run the tools of external MCP servers. Which servers exist and which tools each exposes is resolved at runtime, so a new server is a config line, not a code change.

## 1. Responsibility boundary

1. It offers two operations: a `list` query over servers and their tools, and a `call` that runs named tools with arguments.
2. It renders each answer as concatenated text; a result flagged as an error fails the call, and any non-text content is reported as unsupported.
3. It does not define or validate MCP's own input schema — a malformed argument is the server's error to report — and it does not decide where the session stands or which config file is canonical.

## 2. Design intent

1. One tool, resolved at runtime: the server roster is data, so adding or removing a server never touches Rust.
2. The project's server table replaces the global one whole, never merged, so a project can substitute the global set without inheriting servers it did not name.
3. Servers start lazily on first use and persist until a rescan drops them; a session that never calls the tool never starts a server.
4. A stop ends the call it lands on by ending that server's process tree, and the next call starts it again.
5. The transport uses threads and channels only; no async runtime enters this region.

## 3. Deliberately not done / known limits

1. Text content only: images, audio and structured content are surfaced as unsupported, and a server-initiated request is answered as an unsupported method.
2. The bridge's structured result is not passed on; only the rendered text reaches the model.
