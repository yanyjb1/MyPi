# panels — architecture

## Dependencies

1. A panel reads the door and renders what it read through the shared services alone: the door's reads, the shared templating and formatting, and the shared markdown and figure rendering.
2. A panel may call the drawer's own public entry to open or repaint itself, and no more of the drawer than that.
3. A panel must never reach into another panel, the drawer shell's layout or swapping, the page's conversation and transcript state beyond the session it is handed, or the wire to the door.

## Inside

1. Read into a private copy: each panel pulls what it shows from the door on being opened and keeps that copy itself, never sharing the page's live state.
2. Paint from the copy: the panel fills its own laid markup from what it holds, so a redraw of unchanged content leaves a reader's work untouched.
3. Repaint only itself: when a panel's own read lands it asks for its own body alone to be drawn again, never the whole page.
