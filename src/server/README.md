# server

The server side of mypi: the process that owns the database, the agent loop and the configuration, and answers a front end over a wire; nothing about a front end or a command line lives here.

## 1. Responsibility

1. It hosts four domains — the front-end surface, storage, the agent loop and configuration — behind one wire, and stands them on the operating system below.
2. It owns the process's shared state and lifecycle; nothing here renders, and a front end holds no server state.

## 2. Design intent and principles

1. One mouth per question: the database, the files, the operating system, the loop and the front end's surface are five problems with five rates of change, so each gets one owner and "where does this belong" stops depending on who asks.
2. Directions are one way, downward only: the wire feeds the surface, the surface calls the agent, storage and config, and everything sits on the platform; nothing points back up, and a guard table enforces it as a failing test.
3. The surface is the only edge: a front end learns one vocabulary, and the wire carries the surface's values, because a second edge would only translate them.
4. The loop reads a session once, then appends: identical bytes across laps, restarts and resumes are what a prefix cache is paid for.
5. The server holds no conversation of its own — the database and the config are the two homes of state, memory carries only the residue neither can — and it stops when nobody is watching, noticed by a connection rather than a timeout.

## 3. Invariants

1. One writer: one thread ever writes the database, and one session runs one round at a time.
2. The server renders nothing, and a front end holds no server state.

## 4. Deliberate non-goals and known limits

1. The terminal front end's stop signals, the bridge's stop, and a shell's executable test are unix-shaped.
2. A front end cannot reconnect after the server dies or read the server's log.
3. The config is read once at startup, with no hot reload.
4. Each domain's own README carries the rest of its limits.
