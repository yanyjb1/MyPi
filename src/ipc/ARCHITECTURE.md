# ipc ARCHITECTURE

## Dependency boundaries

- The shared contract is standalone: it imports no server, ui, or transport code, and carries only frame and text shapes, never payload types or operation names.
- The line codec knows bytes, not frames; a frame knows its fields, not their meanings.
- All platform connection primitives are reached only through the platform transport, which selects one implementation per platform family.
- The front-end client is the only entry the ui uses to reach the wire; the backend server is the only entry the server side uses.

## Internal flow

- Concepts: the shared contract shape, the line codec, endpoint discovery, the platform transport, the front-end client, the backend server, and the server's single per-connection writer.
- The backend claims the single-server lock, binds the endpoint, and publishes the endpoint file so a front end can find it.
- An accept loop gives each connection one reader and one writer; every inbound frame is handed to the operation api, and any returned frame is queued on that connection's one writer, so the socket is written in one place only.
- The writer shuts its connection when the outbound queue ends, waking a reader blocked on a dead peer, and each connection's registration is released by a guard however the thread ends.
- The client connects, greets the server, and keeps a read thread feeding one channel through which replies and pushes both arrive; the server stops once no connection has been live for a grace period after waiting a boot window for its first front end, and shuts the operation api down before dropping the endpoint.
