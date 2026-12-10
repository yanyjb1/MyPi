# bridge — architecture

## Dependencies

1. It may reach the layer beneath it and no further: a UI session, the server's IPC contract, endpoint and client, plus the platform's process, HTTP and memory services and the git snapshot it answers a page with.
2. It must never reach into the backend, the database, the agent loop, or the terminal, nor drive another front end's connection.
3. The server keeps no conversation whose frames nobody reads: holding one is a matter of standing up a session of its own and following it, never of keeping state the server has not stored.

## Inside

1. The door reads one request, refuses a client that names no declared adapter or comes from off this machine where that adapter is local-only, turns the body into a frame, and either answers it or makes it a conversation's stream; `host` and `local` are answered here and never cross.
2. The manager keeps the conversations the door holds as its own sessions, and sweeps away one whose connection died or that has had no listener, no running round and no booking for long enough.
3. An adapter is a front end's voice: its manifest entry decides who may come and what it is fed, and its declared categories and text length are honoured in one place that neither assembles nor reorders.
4. The webui is served from disk so a reader edits the page without a rebuild; the browser loads plain modules, and the page keeps one socket per tab.
5. The bridge's loop binds the door, accepts one thread per request, starts each adapter's own program beside itself, and ends every program and conversation on a signal.
