# tests common

The shared harness every end-to-end test draws on: it stands up an isolated copy of the product, feeds the product a scripted stand-in provider, and drives the real terminal front end headless; it holds test scaffolding only and is not part of the shipped product.

## 1. Responsibility

1. It owns the reusable fixtures that let a test talk to and observe a real product instance without repeating setup: an isolated environment around the real server and bridge, a scripted provider, and a headless terminal driver.
2. It does not contain assertions or scenarios of its own; a specific behavior belongs to the test that drives it.

## 2. Design intent and principles

1. Isolation is the harness's job: it mints a private home with its own configuration, database and endpoint per test, and tears every process and file down on drop, so a test cannot leak into the next or into the user's environment.
2. Determinism is the harness's job: the stand-in provider replays queued replies on demand, so a test controls exactly what the product receives and needs no network.
3. The driver is headless by design: the terminal front end is stepped in process with keys and lines injected and rendered off screen, so UI behavior is asserted without a real terminal.
4. The harness borrows the product's public edges and owns none of them; it speaks to the server only across the real wire and the bridge, never through internal modules.

## 3. Deliberate non-goals and known limits

1. It provides mechanism, not judgment: it exposes clients, replies and screen text, and leaves every assertion to the calling test.
2. It reproduces the product on one local machine only; real networks and real providers are out of its scope.
