# bench architecture

The roles inside the benchmark, how control passes between them, and the product edges it may lean on; the design and its reasoning are in `README.md`.

## 1. Dependency boundaries

1. It is an integration peer above the product, not a layer within it: it borrows the wire vocabulary, the session and terminal front end, the single storage fact needed to locate a database, and the platform, without owning any of them; nothing in the product references it.
2. It must reach the server only across the real wire and the filesystem, never through the server's internal modules, so a benchmark cannot quietly bridge a boundary the product keeps.
3. It is the one place allowed to bind a front end and a server into one process tree, because measuring them together is the whole point; no product code may take that same shortcut.

## 2. Roles and control flow

1. The orchestrator is the only entry and owns the lifecycle: it builds the isolated world, starts the stand-in, launches the per-session workers, walks the growing milestones, and folds every result and sample into one report.
2. The stand-in provider is a local server the server-under-test trusts as a real API; it answers deterministically in the provider's protocol, streaming its answer in chunks, and knows nothing of stages or scoring.
3. A worker wraps exactly one headless session in its own process: the in-process driver inside it injects user events and times frames, then the worker hands its result back to the orchestrator through a file, never by direct coupling.
4. The sampler runs an independent thread beside the workload, sampling per-process memory and CPU without knowing the stages, while memory peaks are read from the operating system's own high-water figures rather than derived from those samples; the orchestrator starts it before and collects aggregates after.
5. Control only flows outward from the orchestrator — it launches, waits and merges — while results flow back as files and samples, so workers never talk to each other.
