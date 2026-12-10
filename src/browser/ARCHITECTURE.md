# browser — architecture

## Dependency boundary

1. Allowed inward: the configuration value types for browser options, site rules and their region parts, all handed in by the caller as values; nothing here opens a configuration file.
2. Allowed outward: platform services for the data directory, the process tree, the stop signal, address encoding and entity decoding, plus the WebSocket, HTTP and base64 crates a protocol and a screenshot need.
3. Forbidden: this domain touches no api door, no storage and no front end, and a lower layer never reaches back up to the tool layer that called it.
4. The search loop knows no engine's internals: each provider keeps its own selectors, hidden containers, empty marks and tracking-link shapes, and the loop only walks pages and removes duplicates.
5. Callers: the browser and search tools enter through one run entry plus one image-card reader, a session's end closes its tabs, and process exit calls shutdown once.

## Internal flow

1. An operation is admitted by a process-wide permit that allows two at once, then dispatched by kind and answered as the text a model reads.
2. The tab pool is the only owner of tab state, keyed by session and by tab kind, so a search never navigates the page a work call was reading, and it lends one page per session under a slot so that session's calls queue rather than interleave.
3. The lifecycle is the only owner of the browser handle, the seat it answers on and when it ends: it launches lazily on first use, reaps idle tabs and an idle browser on one timer, and closes everything on a signal or at exit.
4. The driver is the only place a protocol is named: a probe decides which kernel the port speaks, one view contract is all the layers above see, pointer planning lives only here, and neither an operation nor a page touches a protocol directly.
5. A page is one tab — navigate, evaluate, read, act, screenshot — and it knows no sessions; the process layer knows no tabs; every ending is named in one place so no layer reads an error's text.
