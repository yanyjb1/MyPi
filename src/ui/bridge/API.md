# bridge API

A signpost, not a spec: field-level truth lives in source. Read this only to know what one frame looks like and where each name is defined, without reading every file.

## Frame shape

Every message on the wire is one object `{"kind", "name", "payload"}`, and `payload` is always an object, possibly empty. `kind` is one of five:

1. `call` reads and changes nothing.
2. `post` writes.
3. `subscribe` opens a turn or turns the connection into a session stream.
4. `local` is the door's own look at this machine.
5. `host` is the door's own keeping of a session.

A refusal answers the request's own `kind` and `name` with `{"error": {"kind", "key", "args"}}`.

## Where the real definitions are

1. Which names the server answers, per kind: `src/server/api/route.rs`.
2. Fields a name takes and returns: `src/server/api/{call,post,subscribe}/<name>.rs`, one file per name.
3. The frame itself and the five kinds: `src/ipc/contract/message.rs`, `src/ui/bridge/http/rpc.rs`.
4. Live stream `kind`s (`text`, `thinking`, `tool_start`, ...): `src/ui/bridge/adapter/events.rs`.
