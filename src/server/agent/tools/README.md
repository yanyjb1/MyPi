# tools

The tool layer: one table of tools, one front door for every call, and one manual beside each family. A tool is a function over the environment it is handed: it reads what it needs from that environment, answers one output, and never opens the database, the configuration file or the loop.

## 1. Design intent

1. **One front door.** Argument decoding, effect stamping, output measurement and the live events happen once, so a new tool cannot forget one of them and cannot speak into the conversation directly.
2. **The list decides.** A profile names what a session may call and this layer never second-guesses it; the one correction happens when a child is spawned, so no check repeats on every call.
3. **Ports, not dependencies.** Every read this layer must not own, whether memos, history, jobs, children or a browser, arrives inside the environment as a trait, so no tool holds a database handle.
4. **Positional parameters.** One parameter table feeds both the schema the model reads and the parser that reads the call, so the two cannot drift apart.
5. **Effects land with their result.** A memo, an alias or a sub-session cannot exist without the tool result that caused it, and one transaction owns both.

## 2. Boundaries

1. A tool reads only the environment it is handed; it opens no database, no configuration file and no loop.
2. A tool never measures or trims its own output, because the front door does; only the tools that bound their own text are exempt, and each states every cap that bites rather than dropping anything silently.
3. The session's list is the whole gate, and no tool adds a condition of its own.
4. One call runs at a time inside a session while different sessions run concurrently, and a tool describes a job or a row instead of starting or writing one.
5. A tool that blocks registers what stopping it means, and a stop wakes that wait rather than being polled; a tool that finishes at once registers nothing and pretends nothing.

## 3. A stopped turn

1. One sentence says the user stopped the turn, and every tool and the front door share it, so the same fact is never worded twice.
2. A call belongs to the turn from the moment the stream began it: a reply the user stopped keeps every call it had begun, each one's arguments cut back to the last whole value and closed into one object.
3. A call that had started keeps what it produced and states the stop; one the stop kept from running still answers and says so; one after a result that ended the round answers nothing at all.
4. A call's own deadline is not a stop, and the call that ends the round is not a stop either: its result asks for the round's end and the turn settles as finished.

## 4. Deliberately not done

- No tool carries a second enablement condition, because whether a session may call one is a profile's business, settled when the session is booked or the child spawned.
- The layer never asks a front end to read a tool's prose: the structured payload beside the text is what a front end draws.
- The two line-locating editors never coexist, because two ways of locating one change pull the model apart; a profile naming both keeps the anchored one.
