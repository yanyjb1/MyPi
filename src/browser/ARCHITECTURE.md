# browser — architecture

What is here, what each file holds, and who talks to whom; current state only.

## Files

- `mod.rs` — declares the modules, exports `WebArgs`, `Setup`, `run`, `close_session`, `shutdown` and the Bing image card reader.
- `session.rs` — a session's end: its tabs, and what its reads had shown the model, are let go.
- `args.rs` — `WebArgs`, the shared input shape of every operation, including the `main` world switch.
- `artifact.rs` — the files the model reads back: one writer, named for the site and numbered.
- `halt.rs` — the ways a call ends: `Stopped`, `Reset`, `Missing`, and the test that tells them apart.
- `seen.rs` — what each session last read: one record per session, its address and its prose.
- `run.rs` — the two-operation permit, the in-flight count, and the `op` dispatch.
- `url.rs` — URL normalisation, percent and base64 decoding, and the site-shaped file name.

### The browser itself

- `process/mod.rs` — declares the process modules and re-exports the handle, `launch`, `profile_dir` and `port_alive`.
- `process/browser.rs` — one browser handle: its process tree, `seat`, `alive`, `stop`.
- `process/launch.rs` — both launch argvs, the fork, the port wait, and the two-attempt kernel discovery.
- `process/profile.rs` — where the persistent profile lives.
- `process/port.rs` — finding a free debugging port, and checking that one answers.
- `driver/mod.rs` — declares the driver modules, the shared action timeout, and re-exports the contract.
- `driver/view.rs` — the contract: `Tab`, `World`, `Key`, `Clip`, and the `View` every kernel answers.
- `driver/kernel.rs` — `Kernel` and `Seat`: which protocol a browser speaks, and adding, listing and dropping its tabs.
- `driver/script.rs` — `quoted` and `clusters`: a selector made a JS literal, and a value split one grapheme cluster at a time.
- `driver/probe.rs` — which kernel a port answers: the BiDi tab list first, then the DevTools one.
- `driver/wire.rs` — the WebSocket both kernels ride: ids matched, one request in flight, `Knocker` for the stop.
- `driver/cdp.rs` — Chromium: `/json/list`, `/json/new`, `/json/close`, the per-tab socket, the isolated world.
- `driver/bidi.rs` — Firefox: the session socket, `browsingContext.*`, `script.evaluate`, `input.performActions`.
- `driver/input.rs` — the pointer state machine: a remembered position, an eased approach, the hold and release a drag rides on, and one cluster at a time for a short value.
- `page.rs` — one tab: navigate, evaluate, DOM, the settle wait, the screenshot (viewport, whole page, or one element measured to a `Clip` box), the reconnect on a reset.
- `lifecycle/mod.rs` — declares the lifecycle modules and re-exports `Setup`, `seat_of`, `bring_to_front`, `shutdown` and `touch`.
- `lifecycle/state.rs` — the process-wide state: the lazy start, the cached seat, `bring_to_front`, and the shutdown.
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

- `search/mod.rs` — declares the search modules and re-exports `run`, the engine list and the Bing image card reader.
- `search/run.rs` — the page walk: pages 1..=N, deduplication, the gate handoff.
- `search/page.rs` — one result page: navigate, count the hits in the page until the count holds, then read the DOM once, tidy, and the recovered page after a gate.
- `search/output.rs` — the answer text: provider, the page range, the count and a numbered list.
- `search/pace.rs` — the pauses between pages and between redirect lookups.
- `search/provider.rs` — `SearchProvider`, including the page-side count each engine answers, provider lookup, redirect settling, external-host filtering.
- `search/hit.rs` — `Hit`, the dedup key, first-seen deduplication.
- `search/bing_image.rs` — the Bing Images card reader: one settled result page, its `a.iusc` cards read from their own JSON, answering file, page and caption for the tool's `IMAGE:bing` source.
- `search/providers/` — Google, Bing and Baidu in their own files, and `table.rs`, the static registry of names and providers.

### html

- `html/` — the page as text: its own `README.md` and `ARCHITECTURE.md` stand beside the sources.
- `html/tree.rs`
- `html/filter.rs` — the global filter: the subtrees and class tokens no page is read for, whatever site it came from, applied before any site rule.
- `html/markdown.rs` — the tree as Markdown: what a page's kept prose reads like.
- `html/control.rs`
- `html/control.js` — the scan itself, compiled in: the global filter, then one site rule, answering the kept HTML and every control that survived in it.

## What it talks to

- **`server::config`**: the value types `BrowserOptions`, `Rules` and `Part`, and nothing else; every one of them arrives as a value from the caller, so this domain opens no configuration file.
- **`platform`**: `env::data_dir` for the default profile root, `proc::Process` for the browser's tree, `stop::Stop` for the turn's stop signal, and `url::encode_query` and `entities::decode` for the addresses it builds and the prose it reads.
- **Crates**: `tungstenite` for the WebSocket, `platform::http` for the DevTools and BiDi HTTP endpoints and the redirect lookups, `base64` for a screenshot, `url` for the addresses.
- **Who calls it**: `server::agent::tools::browser`, which calls `run` for every operation, and `server::agent::tools::search`, which calls `run` for a text search and asks `find_image` for the Bing image cards; the loop's `unbook` calls `close_session` so a session that ends takes its tabs with it; `main` calls `shutdown` once the IPC server returns.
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

find_image ─────────→ tabs::with_search → page → driver::View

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
