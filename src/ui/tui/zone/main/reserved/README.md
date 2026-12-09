# reserved — the strip above the editor

The reserved sub-zone is a desk for temporary hands. Today the roster has three: the completion popup, the usage panel, and the memo panel. At most one hand is on duty, its height is frozen on arrival, and it leaves before another sits down.

## 1. Design / Schema

### The desk

- `completion: CompletionService` — the completion hand.
- `usage: UsagePanel` — the usage hand.
- `memo: MemoHand` — the memo hand.
- `on_duty: Option<Hire>` — who is sitting at the desk.
- `report: Option<Report>` — the frozen report: rows, keys.
- `want: u16` — rows the main zone allocated.
- `reply: Option<Reply>` — a replacement waiting for the input zone.
- `cwd: String` — the workspace paths complete against.
- `queued: usize` — sentences waiting in the slot, as the input zone counts them.
- `shared: Shared` — the post box, the one color and the draft.
- `locals: Vec<Local>` — asks the desk owes the app itself.

`Hire` is `Completion`, `Usage`, or `Memo(MemoAsk)`. The desk claims no key of its own: it only borrows them through a hand's report.

### The hand contract

A hand answers `report()` with the rows it needs and the keys it borrows; both are fixed from arrival to departure. It may also implement:

- `arrived()` — before the first report.
- `ready()` — the desk waits for this before freezing the height.
- `stays()` — `false` drops the hand.
- `on_event(event, content)` — one bus event.
- `place(cwd)` — the workspace, handed over on arrival and on every change.
- `text(text, cursor)` and `col(col)`.
- `on_key(key) -> Option<Reply>`.
- `draw(width, rows, accent) -> Vec<Line>`.
- `left()`.

`Reply` is `Replace { from, to, text }`; indices are char indices. The input zone applies it.

`IDLE_ROWS` is one blank row, so the layout does not jump when a hand arrives or leaves. `MAX_ROWS` is 8: whatever a hand reports, the desk clamps the strip to eight rows, and the desk only pads or cuts what comes back.

### The usage hand

One answer, one table. The main table is the session's own bill, one row per model. Under its last row, when the subagents' pool carries any token, a section: the rule `+- - - - Subagents - - - -+` (its width is the table block's width; English shortens to `SUB` with the table's own abbreviations, Chinese stays 子代理; a block too narrow for the frame leaves the bare word), then one row per model — the same `Row` cells, the same width plan, under the main table's own header, so both tables always align. The section scrolls with the main table and its rows take the cursor: `↑↓` walk from the main table's rows into the section's and back. The pill's `(+x)` and this section read the same pool.

Every width is measured over the rows the panel actually draws, the subagents' section included, so an amount that exists only under one section still gets its room. One tier is picked per frame, widest first:

1. Room: the address as the label, exact counts, full heads.
2. Narrowed: the display name and provider, percentages, full heads.
3. Shortened, English only: the same label, percentages, `Mo` `To` `In` `Ou` `CR` `CW` and `TT` `CHR` `Rds`.
4. Columns leave, widest first: cache write, cache read, output, input.
5. Last: the label is clipped to what the strip holds.

The total column is money, and money is never shortened at any tier: it takes its natural width, and only the label gives way. The other cells are cut to the width the plan hands them, so no line is wider than the strip. This is the only panel with a config key: `config.ui.tui.zone.main.reserved.usageAlign` places its block as `left`, `center` (the default) or `right`.

The four token columns are one partition of that model's own total: `Input` is the prompt no cache reported, then `CacheRead` and `CacheWrite`, then `Output`. A percentage column is that column over the same row's total, so one row's four percentages add up to 100 whatever the other rows did.

`ALIGN_KEY` is asked on every usage hire, and the answer reaches the panel through `("call", "config")`.

### The memo panel

`MemoHand` keeps two things: `items` — every name in both scopes with its newest text, decoded from `call memo list` — and one `face`.

1. `List`: a head row and one row per name — scope (7 cells), name (4–24 cells), the newest text's first line.
2. `History { scope, name, versions, selected, loaded }`: the name and its versions, newest on top.
3. `Read { scope, name, versions, selected, row }`: one version whole, every line wrapped to the panel.

The strip is eight rows whatever the face draws: no blank row above, seven rows of body, and one row at the bottom for the note, centered in the panel's own block. Until `call memo list` answers the body is blank; an answered empty list says so, and a history shows only its head until its versions land. Every row keeps the block's left margin, the blank rows a short face leaves under its body included, so the panel reads as one placed block whatever it holds.

Keys, borrowed while the panel is on duty: `↑↓` with `k`/`w`, `→` with `l`/`d`, `←` with `h`/`a`, `Enter`, `Shift+Enter`, `Esc`. In the list `Enter` and right open the selected name; `Shift+Enter` sends `del` for it. In the history `Enter` copies the selected version and left returns. `Esc` leaves.

- **Reads.** `list` reaches both scopes in one answer; `history` asks for one name. Scope is not a list argument.
- **Writes.** `add` and `mod` append a version, `del` removes every version of that name. The write's answer sets the note and asks for a fresh list; nothing lands in the transcript.
- **Copy.** The hand puts `Local::Copy` in the desk's own list; the main zone carries it up, and the loop writes an OSC 52 sequence to the terminal.
- **The note.** The last row of the strip, centered in the panel's block: the result of a write, a delete or a copy, and the wording of any refusal. It is cleared when the next ask arrives.
- **Scrolling.** A list window follows the selection. In a read the selected line's first wrapped row sits at the top of the body, so its continuation rows follow below it; the last lines leave blank rows under them rather than pulling the line back up.

### Frames

- Every completion hire asks `call pools`; the answer goes straight to the hand on duty.
- Hiring the usage panel asks `call usage`; the panel decodes `groups` and `subagent_groups` and keeps what it draws.
- Hiring the memo panel asks `call memo list` first so the body opens with names, then the ask that opened the panel. `("call", "memo")` and `("post", "memo")` both reach the hand.
- The desk hears `cwd` from the bus and hands it to the hand on duty: a draft's `/cdp` and a session's move both arrive that way.

### Lifecycle

- `hire(who)` calls `left()` on a different current hand, records the new hire, clears the report, calls `arrived`, asks the hand's pools, and feeds it the workspace. A memo ask that arrives while the memo hand is on duty is handed to that hand instead: the seat and the height stay.
- `settle()` drops a hand whose `stays()` is false and takes the report of a fresh hand once `ready()` is true; `MemoHand` never waits, its eight rows are fixed.
- `request_height` returns `min(report.rows, MAX_ROWS)`, or `IDLE_ROWS` while no report is frozen; `assign` records the allocated rows, at least `IDLE_ROWS`; `borrowed` returns the report's keys.
- `deliver_action` passes a key to the hand, stores any reply, and drains what the memo hand asked for.
- `detach` calls `left()`, then clears the seat, report, reply and rows, and drops the memo hand's state; the workspace stays, being where the app runs rather than a row's field. Both `attach` and `detach` reset the usage panel: its rows, its load flag and its selection belong to one session, while the language, the currency, the alignment and the model display names outlive it.

## 2. Design intent

- **One seat.** A second panel would have to fight the first for the row and the keys; there is exactly one desk.
- **A frozen height.** The strip never grows or shrinks while a hand is sitting: the input and the transcript would both move under the reader.
- **A hand is a part of the input.** It borrows the editor's keys and draws its own rows; it never talks to the session itself, it asks the desk.
- **The word decides.** The input asks for the hand on every edit of a trigger word, so deleting a character and typing the level again reopens the same popup; Esc is the only thing that keeps one word closed, and it is spent as soon as the word changes.
- **Names are asked on every hire.** The completion hand holds the seat until the answer lands, so the popup opens with its height already fixed; a hand that is merely dismissed leaves at once. Model, profile and skill names all come from one `call pools` answer, so this hand reads no file and holds no directory of its own.
- **The height counts the level, not the word.** A completion locks the row count of the level it opened on — the whole command table, one directory's entries, the whole name pool — and keeps it through every later level of the same completion, so narrowing the word never resizes the strip.
- **Data flows down.** The desk owns the workspace; a hand is handed it, never reads it from a global.
- **The strip is occasional.** Eight rows is the ceiling whatever sits in it: the transcript is what the reader came for, and the strip must not push it away.
- **Widest first, and money last.** The panel spends the width it is given before it gives anything up, and the one figure a reader is looking for is never the thing that goes.

## 3. Unresolved

1. The completion popup's anchor column is pushed after the first draw; the first frame of a hire draws at column zero.
2. A failed `call pools` leaves completion without model, profile or skill names until the next hire.
3. Copy goes out as OSC 52 and the terminal answers nothing: one that refuses the sequence leaves the note claiming a copy that never reached the clipboard.

## 4. Config fields

- `config.ui.tui.zone.main.reserved.usageAlign` — `left`, `center` or `right`: where the usage panel's block sits.
