# kairos — architecture

## Dependency boundaries

1. This tool reaches the loop only through the job contract: it hands over a job spec and holds the session's job host, while the scheduler, the pool, the per-run output and the wakes belong to the loop and never to this tool.
2. A command is admitted through the shell guard before its job exists, so a job only ever exists for a command that already passed; changing the alias expansion or the guard changes what a job may run.
3. A command receipt is painted through the language layer, while a text receipt carries no coordinates because a note has no code to paint.
4. The session's job host arrives through the source port, attached when the loop books the session, and this tool answers through the engine and the registry like every other tool.

## Internal roles

1. **The tool face** turns one operation into a batch of tasks and answers one receipt per task for a starting batch, or one value for a query batch.
2. **A command task** is admitted at call time and afterwards only spawns its frozen line under a timeout.
3. **A text task** has nothing to run, so it only becomes due on the clock.
4. The service is built lazily per session, so the roles above exist only once something asks for the job host.
