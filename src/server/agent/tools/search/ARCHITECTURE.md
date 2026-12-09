# search — architecture

## Files

1. `mod.rs` — the tool entry: parameters, the text/image dispatch, and the provider list built per feature.
2. `image/mod.rs` — the image sources' shared pieces and dispatch, with Bing compiled only with the browser.
3. `image/http.rs` — the one GET an image source makes, through `platform::http`.
4. `image/hit.rs` — one image result and caption cleaning.
5. `image/output.rs` — the image answer's shape.
6. `image/{wikimedia,openverse,europe_pmc,nasa}.rs` — the open HTTP sources, read here.
7. `image/bing.rs` — the browser image source, which asks the browser domain for its cards; only under `feature = "browser"`.

## Relations

- Depends on `crate::platform::http`, `crate::platform::url` and `crate::platform::entities` for the open image sources, so a picture source needs no browser.
- Depends on `crate::browser` only when the browser is built in, for the text search `run` and the Bing card reader `find_image`.
- Consumed by the engine and the registry like every tool.

## Must stay in step

1. `image::NAMES` (and `image::BING` under the browser) and the tool schema's provider list, so every image source the build carries is offered and reachable.
2. The `IMAGE:` prefix, which is what the dispatch reads to choose the image path.
3. `pages` and the browser's page walk, because the tool passes the count and the domain decides when a page adds nothing new.
