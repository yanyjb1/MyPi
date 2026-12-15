# image — architecture

## Dependency boundaries

1. It is reached only from the search entry, which hands it the environment and one query and takes back one rendered answer; it holds no state between calls.
2. The open sources reach only the platform's shared HTTP client for one GET per query, so a picture source never needs a browser to exist.
3. The one browser-driven source reaches the browser domain only under its feature; a build without the browser compiles neither that source nor its name.
4. It must not touch storage or reach past the environment it is handed; the stop signal, the session and the browser handle all arrive from above.

## Internal roles

1. The dispatch holds the source contract, the name-to-source table, the run context and one query's run; it resolves a name to its one source and renders that source's batch.
2. A source declares its own name and reads its provider's index into hits; it never describes itself in prose and never renders, because publishing and rendering belong elsewhere.
3. The shared result pieces turn a provider's record into one hit, clean a caption to a plain line, and drop what is too small, so every source shares one notion of a usable picture.
4. The shared HTTP walk makes the one GET a source needs, reading it whole as text or JSON and letting the stop cut a read already blocked on the socket.
5. The output renders the source's name, its count and one block per picture, so every source prints the same shape.

## Must stay in step

1. The name table and the dispatch: a source is reachable only when both list it.
2. The context and every source's read: the session's stop must reach each source's HTTP walk, or a blocked read outlives the turn.
3. The size filter and the count asked: extra hits are requested because some are dropped, so the batch still honours the caller's limit.
4. The cleaned caption and the renderer: a caption is one plain line before it is rendered, and an empty one becomes a placeholder.
