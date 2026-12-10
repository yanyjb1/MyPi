# bridge

An HTTP door onto the server for every front end that is not this terminal — a browser page, a chat bot, a script — and the one wire on which several conversations can be followed at once.

## Boundary

1. It carries a front end's frames to the server and the server's back, reading none of their meaning beyond one kind and one name, applied once against that adapter's own rules.
2. It holds many conversations for many front ends at once, which the terminal's own wire cannot do.
3. Two things are the door's own and never reach the server: a look at this machine on a page's behalf, and the keeping of a session for a front end.
4. It does not start the server, understand the shape of any payload, or touch the backend, the database, the agent loop, or the terminal.

## Design intent

1. The postman does not open the mail: names and payloads cross unchanged, and the bridge never assembles new frames.
2. Categories, not shapes: an adapter declares which kinds of piece it receives and how long a text piece may be, while pairing, ordering and layout stay the receiver's business.
3. One connection follows one conversation and asks one question at a time, since a reply names only its kind and its name.
4. A conversation is kept only while it has a reason to live — a listener, an unfinished round, or a hand-over — and keeping is not watching: a kept conversation is forwarded to nobody until some front end follows it and takes it back.
5. One address and one program: a front end reaches the door by connecting, what it wants is said by its method and never a path, and an adapter's own program lives and dies with the bridge.

## Limits

1. A mis-spelled forbid name closes nothing and says nothing, because the bridge keeps no copy of the server's name table to check it against.
2. The LAN switch has no authentication and no encryption, so anyone on the network who names a declared adapter may use whatever that adapter may use.
3. The page's files take no adapter name, so the manifest decides who may use the door but not who may load the page.
