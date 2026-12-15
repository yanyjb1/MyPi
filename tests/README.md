# tests

End-to-end behavioral tests for the real product: each test stands up the actual server and terminal front end, drives them across the public IPC wire and HTTP bridge, and asserts on observable results; this area ships nothing and does not replace unit-level checks.

## 1. Responsibility

1. It owns black-box behavioral verification of the product's outward behavior — conversations and persistence, session branching and rewind, tool chains, commands, live multi-client sync, the HTTP bridge and the terminal — by observing what the product does, not how it is built.
2. It does not test private internals, mock the product under test, or ship as a runtime feature.

## 2. Design intent and principles

1. Drive the product, not a copy: every test runs the real server and front end, so a pass reflects a behavior a user can actually reach.
2. Every test is an island: its own temporary configuration, storage, endpoint and processes, torn down when it ends, so tests never share state or touch the user's real environment.
3. A deterministic stand-in provider answers at the network edge in the provider's own protocol, so results are reproducible and never depend on a live network or a real model.
4. The public boundary is the only truth: assertions read the frames crossing the wire, the responses on the bridge, the rows persisted, and the rendered screen — never in-memory internals.

## 3. Deliberate non-goals and known limits

1. It only exercises behavior end to end; per-function coverage and proof of internal invariants are out of scope.
2. Because the provider is a stand-in, the real provider's semantics and real-network latency are outside what these tests can confirm.
