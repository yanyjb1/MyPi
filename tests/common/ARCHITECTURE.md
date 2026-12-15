# tests common architecture

The roles inside the harness, how they hand control to one another, and the product edges they may lean on; the design and its reasoning are in `README.md`.

## 1. Dependency boundaries

1. The harness sits outside the product as an external consumer: it touches the product only across the public IPC wire, the HTTP bridge and the terminal front end's own entry, never through the server's internal modules or state.
2. It owns its own scratch world — a temporary home, database, endpoint and spawned processes — and reaches the operating system to create and reap them; nothing it creates survives the test.
3. The stand-in provider binds a local port and speaks the provider's protocol at the network edge, so the product under test sees a real API while no traffic leaves the machine.

## 2. Internal flow

1. Concepts: the environment, the scripted stand-in provider, and the headless terminal driver — with the environment as the orchestrator that owns their lifecycle.
2. The environment seeds a private home, launches the real server and the bridge when asked, waits until the wire answers, and hands the test a client; it tears it all down on drop.
3. The provider runs beside the server and hands out queued replies one turn at a time, recording what the product sent so a test can inspect the outbound request.
4. The driver opens the real front end against an endpoint, injects keys and prompt lines, drains live frames into an off-screen render, and exposes the resulting screen text for assertion.
5. Control flows outward from the environment — it starts, hands out and reaps — while the provider and driver each serve one test and never talk to one another.
