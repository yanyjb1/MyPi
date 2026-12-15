# statusline — the standing-facts row

## Responsibility boundary

This subsystem renders the single fixed-width row of standing facts above the editor: it lays out a set of decorations, drops the least important when the row is too narrow, and paints them in the live accent's colors. It only reads the followed row's snapshot; it owns no session data and changes nothing.

## Design intent

1. One line, always full: the row is a single fixed-width line that simply drops low-priority decorations when it cannot fit, rather than wrapping or scrolling.
2. Priority over position: each decoration declares a side and a rank, and the layout keeps what fits by rank rather than a fixed order, so the facts that matter survive a narrow terminal.
3. Read-only over the followed row: every decoration is a pure view of the followed session's facts, so the row holds no session state of its own.
4. State only where time matters: the few decorations that change on their own — an activity animation and a periodically rescanned workspace state — carry their own small clock; everything else is recomputed from the snapshot.
5. Colors from the live accent: the whole row is painted from one accent-derived snapshot taken per frame, so a theme change never leaves it half-recolored.

## Deliberately not done / known limits

1. A fact whose source has not answered shows an unknown marker rather than being hidden.
2. A decoration pushed below the width budget is omitted entirely rather than truncated mid-fact.
3. Color roles are fixed rather than user-configurable per decoration.
