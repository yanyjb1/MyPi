# server architecture

The roles, relationships and threads of the server side; the design and its reasoning are in `README.md`, and each domain's own files and relationships are in its own `ARCHITECTURE.md`.

## 1. Dependency boundaries

1. The wire sits beside this folder and both halves share it; the operating system sits below every domain, and the entry point starts the wire.
2. Layering flows one way downward: the wire feeds the surface, the surface calls the agent, storage and config, the agent calls storage, config and the platform, and storage and config call the platform; nothing points back up.
3. The guard table lists, per module prefix, what it must never reference, and a violation fails a test, so the layering is enforced rather than remembered.
4. Everyone reads the database through storage's read pool and every file through config, and the platform is the only asker of the operating system.

## 2. Threads

1. The storage writer — created by the surface's state, lives until the process ends.
2. The live line — created by the surface's state, lives until the process ends, with one queue in the order the loop sent.
3. A round or a compaction — created by the surface, lives one round.
4. The wire's accept loop, and one thread per connection where a watch turns that thread into the stream's writer.

## 3. Parts that must stay in step

1. The guard table and the module graph, so a file that moves keeps the rules naming its prefix.
2. The surface's shapes and the wire, since the wire's enums name them and a new shape crosses only if they do.
3. Config's key prefixes and its readers, so a new key goes into the reader matching its area.
4. Storage's column lists and the block columns the agent's cut fills.
5. The platform's stamp shape, with one producer and one parser, because it is the shape the database stores.

## 4. Not wired yet

1. The terminal front end's stop signals, the bridge's stop, and a shell's executable test are unix-shaped.
2. Each domain's own `ARCHITECTURE.md` carries its share of the rest.
