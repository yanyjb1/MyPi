# http

The wire layer of the bridge: it reads one request off a socket, decides who is calling, turns the call into a frame for the server or a stream back, and answers the bridge's own machine and session questions without letting them cross.

## Boundary

1. It owns only the wire — reading a request, admitting or refusing the caller, translating the body into a frame, and writing the answer or holding a stream; it reads no meaning into a payload beyond the frame's kind and name.
2. It answers the door's own questions itself — this machine's directories and their git state, a cited page's title, and the keeping of a session for a front end — never letting them reach the server.
3. It does not hold conversations or decide when one dies, understand payload shapes, or touch the backend, the database, the agent loop, or the terminal.

## Design intent

1. Just enough HTTP: only the smallest slice of the protocol a local bridge needs, and nothing more.
2. The postman does not open the mail: names and payloads cross unchanged, and the door never assembles new frames.
3. A caller names its adapter in exactly one place, and the door uses that name only to pick the adapter and to check whether the caller is allowed in.
4. One connection asks one question at a time and may stay open between them; a follow becomes a stream, which ends the connection's ordinary life.

## Limits

1. The door keeps no copy of the server's name table, so a mis-spelled forbidden name neither closes it nor says anything.
2. Admission weighs the caller's address and the adapter's locality, but the door holds no credentials of its own.
