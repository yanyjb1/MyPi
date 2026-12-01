# browser

The `browser` tool entry: one call's `type`, `target` and `value` become `WebArgs`, and one call goes to the browser domain.
The browser, the tabs, the providers and the HTML conversion live in `src/browser`, and this tool is the model's verb.

## 1. Design / Schema

1. `type` — `read`, `open`, `click`, `fill`, `double_click`, `drag`, `select`, `scroll`, `eval` or `screenshot`.
2. `target` — what the operation acts on: the URL for `read`/`open`, the CSS selector for `click`/`double_click`/`fill`/`select`/`drag` (the source to grab) and `screenshot` (the element to clip), and `main` for `eval` to run in the page's own world.
3. `value` — the payload: the text for `fill`/`select`, the destination selector for `drag`, the pixels for `scroll` (600 by default), the JavaScript for `eval`, and `dom` (or `raw`) for `read` to answer the DOM file instead of Markdown.

`browser` takes no array, and one call is one operation on the session's work tab.
Every operation is dispatched by the domain, so the browser's lifecycle, the tab pool, the search engines, the site rules and the output shapes are in `src/browser/README.md`.
The browser keys and the site rules are read by the configuration loader once and handed to the domain as a `Setup`; this tool passes it on and reads no file.

### The memo

An `eval` call answers its script's own coordinates beside the page's reply:
`{"spans": [[line, from, to, ink], …]}`, each entry on the script text's own 1-based line, its two edges UTF-16 units and half-open, and `ink` one of `comment`, `keyword`, `function`, `string`, `number`, `type`, `operator` or `punctuation`. The suffix alone names the language: the script is stained as a `.js` file, and a script its language stains nowhere carries no memo. Every other operation carries none, because a page, a click and a screenshot have no code to paint.

## 2. Design intent

- **A verb, not a browser.** The tool layer maps arguments, and the domain decides when a browser starts, how many tabs exist and when they are reclaimed.
- **Three fields, one operation.** `type`, `target` and `value` carry every operation, so the model fills no operation-specific switch and no operation's unused field sits in the schema to mislead it.
- **The browser is optional at build time.** `browser` is the cargo feature `browser`, on by default, because the browser stack is the largest dependency in the crate.
- **The work tab is separate.** `browser` drives the session's work tab and `search` owns the search tab, so two operations never steer one page.

## 3. Unresolved

See `src/browser/README.md`, since the tool layer adds none.

## 4. Config fields

None at the tool layer, because the configuration loader reads the domain's keys and passes them as a value.
