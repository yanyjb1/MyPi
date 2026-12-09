# reserved — architecture

What each file holds, who calls it, and what it depends on. Current state only.

## Files

- `mod.rs` — `ReservedZone`: the seat, the frozen report, the frames it decodes; private.
- `hand.rs` — `Hand`, `Report`, `IDLE_ROWS`, `MAX_ROWS`, `window_start`; private.
- `pools.rs` — `Pools`: model addresses, profile names and scoped skill names, decoded from `call pools`; private.
- `hands/mod.rs` — the three hands, and the rendering they share; private.
- `hands/render.rs` — `Align`, `block`, `Grid`, `clip`, `fit`, `right`, `wrap`: how a placed block and its grid rows are drawn; private.
- `hands/completion/` — `controller` (the hand), `engine` (candidates), `popup` (drawing); private.
- `hands/usage/` — `intake` (raw answers into rows, and the panel's state), `table` (the width plan, the subagents' section, and the drawing), `keys` (the borrowed keys and what they do); private.
- `hands/memo/` — `intake` (raw answers into names and versions, and the panel's state), `table` (the three faces and the note row), `keys` (the borrowed keys, the moves and the effects); private.

## What it exposes

To `Main` as calls on the zone itself: `kinds`, `borrowed`, `deliver_event`, `deliver_action`,
`attach`, `detach`, `hear`, plus `super::pane::Pane`'s `request_height` and `assign`.

To `Main`: `hire`, `text`, `col`, `take_reply`, `take_locals`, `render_rows`. The list it carries holds
`Local::Copy` alone: every memo ask the desk writes is posted straight into the box.

To `Input`: nothing directly; the main zone carries `Reply` across.

## What it calls

- `ui::tui::zone::{Frame, TermSize, Claim, Kind, Local, Shared, name}` and
  `super::desk::{Hire, Reply}`.
- `ui::tui::action` for keys, `ui::tui::theme::Accent` for the accent.
- The completion hand owns `Candidate` under `hands/completion/`; the command table belongs to the input zone.
- `crate::git` is not called here; the statusline owns that.

## Who calls it

`MainZone` only: `arbitrate` -> `request_height` / `assign`, a claimed key -> `deliver_action`, a frame
-> `deliver_event`, `render` -> `render_rows`, `deliver_hires` -> `hire` / `text` / `take_reply`, the bus
-> `hear`.

## What it does not know

The history zone, the session, the editor's text (it is fed), the socket, the database, the agent
loop, the picker, and the tree.

## Must stay in sync

1. `Hire` with `ReservedZone::hand`'s match.
2. `Report.keys` with the keys the hand actually reads.
3. `Pools` with the `call pools` answer, asked on every completion hire.
4. The completion hand's `ready` / `stays` with the desk's report freeze: names land before a height
   is taken, and a hand still waiting holds the seat.
5. `UsagePanel::take` with the `call usage` answer.
6. `ALIGN_KEY` with `config.ui.tui.zone.main.reserved.usageAlign` in the server's key table.
7. `MemoAsk` with the two doors it names: `call memo`'s `list`/`history` and `post memo`'s
   `add`/`mod`/`del`, whose answers the hand decodes.
8. Every hand's `report().rows` with what it draws: the desk clamps the body, never the hand. The memo
   hand alone reports a fixed `MAX_ROWS`, since the strip shows text and must not resize.
9. `render::block` with the widths each face measures: a block is only ever as wide as the widest line
   its own rows need, and never wider than the strip.
