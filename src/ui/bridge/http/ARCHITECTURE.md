# http — architecture

## Dependencies

1. It may reach only what lies directly beneath the bridge: the server's IPC frame contract, the adapter manifest with its declared categories and text length, the conversation manager that holds sessions, the bridge's own options, and the platform's HTTP, process and git services.
2. It must never reach the backend, the database, the agent loop, or the terminal, nor start the server, nor drive another front end's connection.
3. It is entered only by the bridge's loop, which hands it one accepted connection; it opens no further part of the bridge on its own.

## Inside

1. A reader takes one request off the wire and a writer says one whole answer, opens an endless stream, or sends one piece; neither knows what a frame means.
2. A gate decides admission: it trusts the single header that names the adapter and refuses a caller that names none, or that comes from off the machine where the adapter serves only this machine.
3. A translator turns the body into a frame, refusing a kind the bridge does not carry and a name the adapter forbids, and opening the default profile when an initialization names none.
4. Three door-local answers never cross to the server: the machine's listing and git state, a cited page's title, and the keeping or giving back of a session.
5. An orchestrator decides, per request, whether to answer, to ask the server and answer, or to turn a follow into a stream, handles the WebSocket upgrade, and holds nothing the manager does not already keep.
