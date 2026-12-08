# browser

A self-contained domain for reading pages, searching, and driving a browser; the tool layer maps a call's arguments into `WebArgs` and hands it over, `browser` for the work tab and `search` for searches.
Everything below that line, whether the kernel, the protocol, tabs, providers or HTML conversion, belongs here and nowhere else.
It is a cargo feature, on by default, so a build without it has no `browser`, no `search` and no site rules.
It is not part of the tool layer, and the only thing it takes from outside is a `Setup`: the launch values and the bring-to-front switch, read from the configuration by whoever calls in.

## 1. Design / Schema

### One operation

`WebArgs` is the only input, `op` selects the operation, and all other fields are shared.

1. `read` — input `url`, `raw`; work tab; answers Markdown, or the DOM written to a file.
2. `search` — input `query`, `provider`, `pages`; search tab; answers the provider name, the page range, the result count and numbered hits.
3. `open` — input `url`; work tab; answers one status line.
4. `click` — input `selector`; work tab; answers one status line.
5. `fill` — input `selector`, `value`; work tab; answers one status line.
6. `select` — input `selector`, `value`; work tab; answers one status line.
7. `scroll` — input `value`, pixels with 600 by default; work tab; answers one status line.
8. `eval` — input `value`, a JS expression, and `main` to leave the isolated world; work tab; answers the evaluation result.
9. `screenshot` — input `full_page` (the whole page) and `selector` (clip one element); work tab; answers the file path and the byte count.
10. `double_click` — input `selector`; work tab; two presses at one spot, answers one status line.
11. `drag` — input `selector`, the element the press takes hold of, and `value`, the selector it is carried to; work tab; answers one status line.

`run(setup, args, session, rules, stop)` is the whole entry: it takes one of two permits, dispatches on `op`, and returns the text the model reads.

### Two kernels, one contract

The domain names an operation, never a protocol: `driver::View` is what a tab answers for, and `driver::cdp` and `driver::bidi` are its Chromium and Firefox halves.

1. The kernel is found by asking it for the tab list, which is the first thing a seat is used for anyway: the BiDi list is asked first, since Chromium has no `/session` to answer it, then the DevTools list, which Firefox may answer as well. Both failing is one error naming each.
2. Chromium is spoken to on one socket per tab, on `Input.dispatchMouseEvent` and `Input.dispatchKeyEvent`, with `Input.insertText` for a field's value.
3. Firefox is spoken to on the single socket its session names, on `input.performActions` for the pointer and the keyboard, and every command names the tab.
4. A world switch is a parameter, not a second connection: `eval` runs in an isolated world (`Page.createIsolatedWorld`, `sandbox`) unless `main` asks for the page's own.

### Browser process

One browser per process, always headed, launched on the first operation and never before, and `config.server.agent.tools.browser.bin` must name the binary before that launch.

1. The launch names its own port (`--remote-debugging-port=%PORT%`) on a port found free first, so no fixed port is ever probed and no `DevToolsActivePort` file is read.
2. There is no attach mode and no user-agent override: a headed browser with a persistent profile already reports a consistent identity.
3. An owned browser runs in a container of its own and closing stops the whole container.
4. The idle clock is set at launch and at the end of every tab lease; ten minutes without an operation closes an owned browser, tabs and all.
5. `shutdown()` closes the owner and forgets every tab, idempotently, and a signal thread calls it for INT, TERM and HUP.
6. No display is an error, not a fallback: there is no headless mode.

Launch argv, Chromium first and Firefox second; whichever the executable accepts is the one that answers:

```text
<bin> --user-data-dir=<profile> --remote-debugging-port=<port>
      --remote-debugging-address=127.0.0.1 --no-first-run --no-default-browser-check
      --disable-backgrounding-occluded-windows --disable-renderer-backgrounding
      --disable-background-timer-throttling
<bin> -profile <profile> -no-remote --remote-debugging-port <port>
```

Neither argv carries a flag that only claims to hide automation, so the browser is as plain as a person's own.

### Input

A click is a real pointer event, never a page script calling `el.click()`: the browser reports `isTrusted` for what it injects, and a page cannot tell a virtual press from a hand.

1. The target is measured in the isolated world after `scrollIntoView`, so its box is a place the pointer can reach.
2. A press lands inside the element's own area, at a quarter in from a random edge rather than on the exact centre.
3. The cursor covers most of the distance early and decelerates into the target, along a small arc, with jitter and a pause that is longer at either end of the walk.
4. About one arrival in five overshoots by a few pixels and comes back, and the last move lands on the target and rests there, so a hover style shows before the press.
5. A press falls 50–120 ms after the cursor arrives and is held that long, so it is never a zero-duration click.
6. `double_click` presses twice at one spot with 60–120 ms between, and the press count is reported on both kernels' own spellings: Chromium carries the count in the event, and Firefox counts from the two presses itself.
7. `fill` clicks the field, presses it with select-all, and gives it the value; up to 50 characters arrive one cluster at a time with uneven gaps, a letter quick and a word boundary slow, and anything longer arrives at once.
8. `drag` walks to the source, takes hold, carries the pointer along the same curve with small slips, and lets go at the destination, so a move in between carries the held button.
9. `select` opens the menu by clicking it and walks to the option with the keyboard, so the browser performs the choice.

### Search

Three engines, one per call, `google`, `bing` and `baidu`, and the loop walks pages 1..=`pages`, stopping at the first page that adds nothing new, with a 1.5–3 s pause between pages.

```text
google  https://www.google.com/search?q=…&num=10&hl=en&gl=us&udm=14&pws=0&start=10×(n-1)
bing    https://www.bing.com/search?q=…&first=10×(n-1)+1
baidu   https://www.baidu.com/s?wd=…&pn=10×(n-1)
```

- An engine's own knowledge stays in its own file: its result selector, the containers it hides, its empty-page marks and its tracking-link shape all live in `search/providers/`, and the loop knows none of them.
- A result's `href` is not always a destination, because Google mints `/goto?url=<token>` and Baidu mints `/link?url=<token>`; `provider::settle` asks once per hit and drops what does not resolve to an external page, while Bing's `a1<base64url>` is decoded locally.
- Hiding is not removing, because a serialized DOM holds what the page does not draw, so each provider deletes its own empty result containers and re-reads the document.
- A results page may paint after its body settles, so a page counts its hits in the page itself until the count holds still and only then reads its DOM once; an empty-page mark only settles the walk once the budget runs out, never before the page had a chance to load.
- A gate is not diagnosed: `normal()` only answers whether the DOM is the engine's own results page, and anything else is something a human has to clear; once cleared, the page is read where it stands rather than navigated again.
- A stopped walk keeps what it already read: the pages fetched so far are rendered with a line saying the walk was cut short.

### Tabs

`tabs::POOL` is the process's only tab state, and a tab is keyed by session and kind.

```text
(session, TabKind::Search)  → search
(session, TabKind::Work)    → read, open, the actions, screenshot
```

1. Tabs are created on demand and a tab that vanished from the browser is recreated on the next call.
2. Every tab is serial per session through a slot lock held for the whole call, so two calls in one session queue rather than interleave, and the pool lock only guards the maps.
3. A tab closes after 30 minutes without a call on it; the slot counts the calls in flight, so a busy tab is never retired underneath itself.
4. `close_session` closes both of a session's tabs and `unbook` calls it, so a session that ends takes its tabs with it. A tab a call still holds is closed by the last one to leave.
5. The browser's own blank tab is claimed as the session's first tab, so an owned browser shows the session's tabs and nothing else.

### Verification

A gate is not diagnosed: the provider only answers whether the DOM is its own results page, and the domain waits for a human instead of failing.

1. If the `Setup` says bring-to-front the tab is raised once.
2. Every 10 seconds the DOM is handed to the provider's `normal()`.
3. Passing inside five minutes is silent, and the page is read as it stands without a second navigation, and the operation continues.
4. Five minutes without passing returns an error saying the user may be away, and a later retry starts over.

### The permit

At most two operations run at once across the process, and the third waits on a condition variable; the permit is taken once in `run`, so no operation can forget it, and the idle sweep reads the same count.

### Output

`read` answers Markdown, or with `dom` writes the filtered page to `<temp>/mypi/web/<site>-<n>.html` and answers that path; `search` answers the provider, the page range, the count and a numbered list; the rest answer a status line, except `screenshot`, which names its file and its size and, when it holds a `selector`, clips that element's box in document coordinates rather than the viewport.

A read's first line says whether the page had settled (`page: settled`) or the budget ran out first (`page: read on a timeout…`), so a model holding a thin answer knows it may read again rather than assuming the page was empty.

### What a read leaves out, and what it adds

One page is one read: the scan that answers the prose answers the controls beside it, so a read parses the page once and never fetches a second copy of it.

The answer is the page's prose, not its document: a read that names a URL navigates first and waits until the body has loaded and stopped changing, and a page still moving when the budget ends is read as it stands.

- **Every page passes the global filter first.** `script`, `style`, `noscript`, `template`, `svg`, `canvas`, `iframe`, `object`, `embed`, `nav`, `footer` and `aside` are removed whole, and so is any element whose class names it as chrome, before a site rule is even looked up; the prose and the control list then share that same narrowed tree, and `dom` writes it out as it stands.
- **Inline images go.** An `img` whose `src` is a `data:` URI leaves its alt text, because a marketing page's icons routinely outnumber the prose, and an image naming a real address is kept as a link.
- **No Markdown table.** A table reads as one line per row with its cells joined, because the table syntax costs tokens and most pages write spans it cannot hold.
- **Controls leave their words, not their tags.** An element is a control when it is interactive by nature, wears an interaction role, or carries a handler; a `button`, `input`, `select`, `textarea` or `summary` contributes the text it shows, and its handle lives in the `operable` section, which names each control's kind for `click`, `fill` and `select`.
- **A control is named once.** Widgets nest, so a chain answers once: a widget beats the shells around it, and a shell whose subtree holds a widget leaves the entry to that widget.
- **A plaintified region is its words alone.** The element and everything inside it leave the control list, so no link or handler in there is ever offered, while the prose keeps its text with block boundaries as line breaks.
- **A session keeps the prose of its last read.** A read of the same address answers a header counting the lines gone and the lines added, then the added lines alone, while a different address answers the whole page.

### Site rules

A site whose body mixes prose with furniture needs naming, and the naming lives in `<config dir>/web-rules.json` beside `config.yaml`, read once when the configuration is loaded and handed to this domain as a value.
A missing file is given the built-in one on first launch, and a file that cannot be read is named in a notice while the built-in set answers instead.

```json
[
  "web-rulesets/court.json",
  { "match": "^example\\.com/doc/", "keep": [{ "selector": "main", "drop": ["nav"] }] }
]
```

- A set's path is relative to the manifest's own directory, and a set that cannot be read is one warning and one hole while the rest still applies.
- Rules are tried in order, and the first whose `match` (a regex over `host + path`, never the query) matches the page is the rule that applies.
- `keep` is the prose: each entry names one region, several are read in order and concatenated.
- `drop` and `plaintify` apply inside their own entry only, and the `operable` section obeys the same regions: a dropped subtree answers neither prose nor control, a plaintified one answers prose alone.
- When no rule matches, or none of a rule's selectors resolve, the page is read whole — the global filter still applies, because no rule is a site's silence, not its exemption.

## 2. Design intent

- **A domain, not a tool.** The browser's behaviour is its own, covering when to start, how many tabs, when to reclaim them and when to die.
- **Always headed.** A challenge needs a human in front of a window, and a headed browser carries fewer automation tells than any headless mode.
- **One browser per process.** One persistent profile keeps logins, one window keeps the user able to supervise, and one tree gives the exit path a single handle.
- **The kernel is asked, not guessed.** Two protocols run from the same launcher, and the port answers which one it speaks; a config key or a file name would be a second guess that can disagree with the binary.
- **A real pointer.** A page script that calls a click method leaves a fingerprint no site has to trust, while an injected press arrives the way a hand's does.
- **Two tabs per session.** A search tab may be replaced freely and a work tab must survive between `open`, `click`, `fill` and `read`, and a session that ends closes both.
- **Configuration arrives as a value.** This domain reads no file, so a session cannot disagree with the process about which browser to drive.

## 3. Unresolved

- macOS has no parent-death equivalent, so only the explicit exit path covers it there.
- The parsers are tuned against captured live pages, and Baidu's visible ads are not separated from organic results.
- A machine without a display cannot use this domain at all.
- A menu that ignores the keyboard cannot be driven by `select`, because the browser performs the choice rather than the script.

## 4. Config fields

1. `config.server.agent.tools.browser.bin` — the executable, required before the browser tool can launch one.
2. `config.server.agent.tools.browser.profileDir` — the persistent profile, where empty means `<data dir>/browser/profile`.
3. `config.server.agent.tools.browser.idleSecs` — seconds of no activity before an owned browser is closed, 600 by default.
4. `config.server.agent.tools.browser.extraArgs` — extra argv appended to whichever launch is tried.
5. `config.web.bringToFront` — whether a verification challenge raises the window.