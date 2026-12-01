# browser — architecture

## Files

1. `mod.rs` — the router: declares `tool` and re-exports `TOOL`.
2. `tool.rs` — the tool entry: arguments to `WebArgs`, and one call to the domain.

## Relations

- Depends on `crate::browser` for `WebArgs` and `run`, and every browser fact stays there.
- Depends on `fs/lang` for an `eval` script's coordinates: the one constructor stains the script text under a `.js` suffix, and the answer rides the result's memo. No other operation carries one.
- Consumed by the engine and the registry like every tool.
- Kept in step with `src/browser/README.md`, since the domain's config keys and operations are the ones this entry names, and a rename on either side is a rename on both.

## Must stay in step

1. The `type` values and the domain's `op` values, which are one list under two names, so a new operation starts in both.
2. The three fields this entry reads and `WebArgs`, because the tool's parameter table is the only place the model learns the names, and `translate` is the only place they become the domain's richer `url`/`selector`/`value`/`full_page`/`main`.
3. `Env::browser` and the `Setup` the domain takes, because the launch values pass through this entry untouched.
4. The `eval` script and the coordinates its card paints: the memo is built from the `value` the call sends, on that text's own 1-based lines, so a new operation with code of its own would need a memo of its own.
