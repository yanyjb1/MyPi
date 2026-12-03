# tui — architecture

What is here, what each file holds, who calls whom. Current state only.

## Files

- `mod.rs` — the module list and the re-exports; public.
- `run.rs` — `run`: the terminal, the loop, the doorbell wait, the exit path; public.
- `wake.rs` — `Bell`, `Woke`: the one queue every door rings so the loop sleeps on a single wait; private.
- `signal.rs` — `watch`: the four stop signals ring the doorbell; private.
- `config.rs` — `ThemeConfig`, `TodoFold`; public.
- `lang/` — the display language and the server's own words; public.
- `action.rs` — `Action`, `Key`, `KeyCode`, `Mods`, crossterm projections; public.
- `term.rs` — `Term`, `Input`, `read`: alternate screen, flags, size, one frame, and a blocking read; public.
- `app/` — `App`: registry, display ledger, delivery, landing, lifecycle, memo; public.
- `zone/` — `contract`, `registry`, `page` (the full-screen chassis), the three major zones; public.
- `theme/` — the live accent, the fixed palette, and the syntax palette a theme file fills; public.
- `text/` — display width, truncation, wrapping, the card frame, and paths as text; public.

## What it talks to

- **Calls**: `ui::session` for the shared connection and the structural window; `crate::i18n` for display text; `crate::git` for the statusline.
- **Is called by**: `ui::tui::run`, from the process entry point.
- **Does not know**: the server process, the database, the socket, the agent loop, or the model.

## Inside

```text
App
 ├── session: Arc<Session>
 ├── zones: Vec<Box<dyn Zone>>   ── Main, Resume, Tree
 ├── owner: Option<ZoneId>
 ├── memo: Memo
 ├── size / accent / attached
 └── finished

MainZone
 ├── history / input / reserved
 └── keys, heights
```

- `App::pump_frame` settles one frame already off the doorbell: an answer to its writer, a push to the showing zone, then its asks.
- `App::deliver` classifies by `kind`, checks the showing zone's declaration, hands the frame over.
- `App::action` resolves the claim, hands the action over, carries the outcome.
- `App::flush` is the only outbound path: it fills in the session id and calls the session.
- `App::tick` runs the showing zone's side effects once a round and lands what it asks for.
- `App::frame` draws only when the showing zone's `revision` moved or its `anim` fell due; otherwise it returns `None` and the round ends without composing a screen.
- `App::wait` says how long the loop may sleep before the showing zone needs its next animation frame; `None` waits forever.

`run` owns the terminal; `App` owns the session.
One round, in order: the size, then whatever the doorbell rang for (a key, a focus change, a stop signal, or a server frame), then the zone's tick, a draw if the frame says so, then a sleep until a door rings again or the next animation frame falls due.

## Must stay in sync

1. `zone::Kind` and the app's frame translation: one upstream class, one declaration.
2. `Action` and `Claim`: a new action kind has to be claimable.
3. `Zone` and every implementation: one method added is four edits.
4. `App::boot` order and the zone that shows: attach first, start second.
5. `Memo` aliases with the zones that write and read them (`tree.focus` is the only one).
6. The accent broadcast and every painter that resolves it.
7. A zone's mutating entry points and its `revision`: a change that skips the bump never draws.
8. `Zone::anim` and the row a clock drives: a time-driven row needs a period, and that period is also the loop's sleep budget, or the row freezes when nothing else changes.

## Not wired

1. Suspend and resume: no trigger path, no handling.
2. The main zone's bus is the only cross-sub-zone channel; there is no other.
