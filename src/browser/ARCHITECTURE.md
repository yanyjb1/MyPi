# browser — architecture

What is here, what each file holds, and who talks to whom; current state only.

## Files

- `mod.rs` — declares the modules, and exports `WebArgs`, `Setup`, `run`, `close_session` and `shutdown`.
- `args.rs` — `WebArgs`, the shared input shape of every operation, including the `main` world switch.
- `artifact.rs` — the files the model reads back: one writer, named for the site and numbered.
- `halt.rs` — the ways a call ends: `Stopped`, `Reset`, `Missing`, and the test that tells them apart.
- `seen.rs` — what each session last read: one record per session, its address and its prose.
- `run.rs` — the two-operation permit, the in-flight count, and the `op` dispatch.
- `url.rs` — URL normalisation, query encoding, percent and base64 decoding.

### The browser itself

- `process/mod.rs` — one browser handle: the free port it found, its process tree, `alive`, `stop`.
- `process/launch.rs` — both launch argvs, the fork, the port wait, and the two-attempt kernel discovery.
- `driver/mod.rs` — the contract: `Tab`, `World`, `Key`, `View`, `Seat`, and the `Clip` box a screenshot cuts to.
- `driver/probe.rs` — which kernel a port answers: the BiDi tab list first, then the DevTools one.
- `driver/wire.rs` — the WebSocket both kernels ride: ids matched, one request in flight, `Knocker` for the stop.
- `driver/cdp.rs` — Chromium: `/json/list`, `/json/new`, `/json/close`, the per-tab socket, the isolated world.
- `driver/bidi.rs` — Firefox: the session socket, `browsingContext.*`, `script.evaluate`, `input.performActions`.
- `driver/input.rs` — the pointer state machine: a remembered position, an eased approach, the hold and release a drag rides on, and one cluster at a time for a short value.
- `page.rs` — one tab: navigate, evaluate, DOM, the settle wait, the screenshot (viewport, whole page, or one element measured to a `Clip` box), the reconnect on a reset.
- `lifecycle/mod.rs` — the process-wide state: lazy start, `seat_of`, `bring_to_front`, `shutdown`.
- `lifecycle/idle.rs` — the activity clock and the idle decision.
- `lifecycle/timer.rs` — the one 30-second thread: idle sweep, then tab reap.
- `lifecycle/signal.rs` — INT/TERM/HUP registration.
- `tabs.rs` — the tab pool, per-key slots with generations, leases, the launch tab's claim, idle reap, `close_session`.
- `verify.rs` — the human-verification wait: 10 seconds between looks, five minutes at most.

### ops

- `ops/mod.rs` — declares the operations.
- `ops/read.rs` — `read`, the settle stamp, and the site-rule narrowing.
- `ops/open.rs` — `open`.
- `ops/drive.rs` — `click`, `double_click`, `drag`, `fill`, `select`, `scroll`, `eval`.
- `ops/screenshot.rs` — `screenshot`.

### search

- `search/mod.rs` — the page loop, deduplication, the gate handoff, the output format, the engine list.
- `search/pace.rs` — the pauses between pages and between redirect lookups.
- `search/provider.rs` — `SearchProvider`, provider lookup, redirect settling, external-host filtering.
- `search/hit.rs` — `Hit`, the dedup key, first-seen deduplication.
- `search/providers/` — Google, Bing and Baidu: each one's selectors, hidden containers, empty marks, and the static table.

### html

- `html/tree.rs` — the HTML reader: one document as a tree, with the closers a source omits closed for it.
- `html/markdown.rs` — the tree as Markdown: what a page keeps and what a reader never sees.
- `html/control.rs` — `expression` fills the scan's one placeholder, `scan` reads its answer, `section` writes the control list.
- `html/control.js` — the scan itself, compiled in: one site rule applied once, answering the kept HTML and every control that survived in it.

## What it talks to

- **`server::config`**: the value types `BrowserOptions`, `Rules` and `Part`, and nothing else; every one of them arrives as a value from the caller, so this domain opens no configuration file.
- **`platform`**: `env::data_dir` for the default profile root, `proc::Process` for the browser's tree, and `stop::Stop` for the turn's stop signal.
- **Crates**: `tungstenite` for the WebSocket, `ureq` for the DevTools and BiDi HTTP endpoints, `base64` for a screenshot, `url` for the addresses.
- **Who calls it**: `server::agent::tools::browser` and `server::agent::tools::search`, which call `run` for every operation, and the loop's `unbook`, which calls `close_session` so a session that ends takes its tabs with it; `main` calls `shutdown` once the IPC server returns.
- **Knows nothing about**: the api doors, storage, the front end.

## Inside

```text
run (permit, Setup)
  → ops::read ──────→ tabs::with_work → page → driver::View
                      rules → html::control::expression → eval → html::control::scan
  → search ─────────→ tabs::with_search → verify::await_human
  → ops::open ──────→ tabs::with_work → page
  → ops::drive ─────→ tabs::with_work → page → input::Act → driver::View
  → ops::screenshot → tabs::with_work → page

tabs::with_* → lifecycle::seat_of → process::launch → driver::Seat::probe
page → driver::cdp | driver::bidi
lifecycle::timer → idle::sweep, tabs::reap
lifecycle::signal → shutdown
```

- `tabs` is the only owner of tab state, `page` does not know sessions, `process` does not know tabs, and an operation does not touch a protocol directly.
- `driver` is the only place a protocol is named: `Seat::probe` decides which kernel answered, and `View` is what every layer above it sees.
- `driver::input` is the only place a pointer is planned, and it asks a `View` to move and press, never a page script.
- `lifecycle` is the only owner of the browser handle: `seat_of` launches, `shutdown` closes and forgets.
- `halt` is the one place an ending is named, so no layer reads an error's text.

## Stopping

The turn's stop reaches this domain as `platform::stop::Stop`, passed from the tool entry into `run` and down to whatever waits, and no wait in here polls it: each one registers what ending it means, and wakes on that alone.

- A page's wire carries a `Knocker`, and a stop aborts it, so a call waiting on the wire answers `halt::Stopped` at once instead of running to its timeout; the `Knocker` belongs to the page rather than to one socket, so a stop outlives the reconnect that replaces it.
- A socket several tabs share names the page calling on it, and each stop carries its page's mark, so a stop ends only the wait it belongs to.
- A pause, whether between result pages, between redirect lookups, waiting for a human to clear a verification or queuing for a permit, is `Stop::pause`.

## Must stay in step

1. `WebArgs` and `tools/browser/tool.rs`: the tool folds the model's `op`/`target`/`value` into this shape, so a field added here needs a place in that translation.
2. `Setup` and `lifecycle::seat_of`: an owned browser caches the idle timeout and the bring-to-front flag at launch.
3. `tabs::POOL` and `lifecycle`: the browser is gone after a shutdown or a relaunch, so every tab id is stale, and both paths clear the pool.
4. `search::provider` and `search/providers/`: the static table is the only registry, and `run` refuses a name it cannot find.
5. `driver::Seat` and both kernels: a tab's id is what its commands name, so a kernel that renames it breaks the pool silently.
6. `platform::proc::Process` and `process::launch`: the fork must happen on the resident thread for the Linux parent-death signal to mean the server.
7. `driver::probe` and both kernels: the probe answers by listing tabs, and the BiDi list stays first, because Chromium cannot answer it while Firefox may answer the DevTools one.

## Not wired yet

1. The three parsers are tuned against captured live pages rather than guaranteed.
2. Baidu's ads are not separated from organic results when they are visible.
3. Windows has no job object yet, and macOS has no parent-death equivalent.