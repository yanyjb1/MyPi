# tests architecture

The roles inside the suite, how control passes among them, and the product edges the tests may lean on; the design and its reasoning are in `README.md`.

## 1. Dependency boundaries

1. The suite is an external consumer of the product, never a layer within it: it reaches the product only through the same public edges a real front end uses — the IPC wire, the HTTP bridge, and the terminal front end's own entry — and never imports the server's internal modules or mutates its state directly.
2. It owns none of the product's resources: the database, configuration and sessions a test uses are throwaway copies in a private location, so no test reads or writes what the user owns.
3. The stand-in provider meets the product at the network edge only, speaking the provider's protocol, so the product under test sees a real API while nothing leaves the machine.

## 2. Internal flow

1. Concepts: the independent test suites and the single shared harness each draws on.
2. A suite asks the harness for a fresh isolated environment and a client onto the product, then exerts the product across its public edges and asserts on what comes back.
3. Suites never talk to one another; their only common dependency is the harness, which hands each its own private world, so order and concurrency do not affect outcomes.
