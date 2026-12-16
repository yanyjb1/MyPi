# platform architecture

How the pieces relate; what this layer is for and the promises it keeps is in `README.md`.

## Dependencies

1. Who this layer serves: any other layer, since it stands beneath all of them; callers only reach it, and it reaches no other layer of ours.
2. What it may touch: the standard library, the operating system, and the crates the hand-written HTTP client cannot exist without — TLS, its root certificates and error plumbing; nothing of ours, in either direction besides the pure services it publishes.
3. The one boundary: the rest of the program must obtain every OS-level answer — the environment, directories, the clock and its offset, the in-memory log, the shell, the process tree, the stop signal, and every outbound HTTP exchange — through this layer, and never by touching OS or standard-library facilities directly.

## Internal roles

The roles fall into a small number of groups, and control flows from a caller into one of them and back:

1. System identity and environment — which family this binary is, and the directories and variables that follow from it, decided at compile time and read on demand through one mouth.
2. Time — one fixed process offset, one stamp shape, and the templates that render two instants into the two halves of a message.
3. Process control — the resolved shell that turns a command line into a program shape, the process tree that carries a command's lifecycle, and the stop signal the work under it waits on.
4. In-memory state — a bounded log ring, the entropy counter, the offset and the shell handed on demand; nothing else is kept across calls.
5. Outbound HTTP — the process's one client, with the TLS it needs, a connection kept alive across exchanges, and a read the stop can cut.
6. Pure services — character-reference decoding, query percent-encoding, and the HTML tree a page's markup becomes; these touch no OS and no process state.

A caller enters through the role it needs; whichever role keeps process state owns that state for the process lifetime, and no role reaches sideways into another's state.