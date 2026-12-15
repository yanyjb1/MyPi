# ipc

The wire between the two mypi processes: one byte stream carrying one JSON frame per line, over a Unix socket or a local-only named pipe. This area owns framing, endpoint discovery, connection mechanics and server lifecycle; it does not know operation names, payload meanings, or the operation table, which belong to api.

## Design intent

- One line, one frame: a lost connection loses at most the frame in flight, and a reader needs no buffering past a capped line length.
- A connection's requests are serial, so a reply repeats the request's kind and name and needs no id or version; frames that push data carry a distinct kind and are never mistaken for a reply.
- ipc stays ignorant of names and payloads, so the transport holds still while the operation table evolves elsewhere.
- The Windows pipe refuses remote clients, keeping the wire on the local machine.

## Deliberate limits

- No reconnect and no replay; a dropped process is not recovered, and holding what already arrived is the api's concern.
