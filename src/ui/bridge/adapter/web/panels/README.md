# panels

The drawer's pluggable views: each panel is one self-contained thing the right-hand drawer can stand in, and nothing more.

## Boundary

1. It owns only what a panel shows: the state a panel keeps while it stands, and the markup and sheet each panel brings with it.
2. It does not own the drawer shell that opens, closes, lays and swaps panels; the page's conversations, transcript and composer; or the wire to the door.
3. It does not reach across panels: no panel knows of, draws, or changes another.

## Design intent

1. A panel is a view, not a page: it is self-contained so the page can add or drop one without knowing what stands inside it.
2. Panels share nothing with one another, so any one can change or disappear without touching the rest.
3. The panel keeps the page's live state out of its drawing, reading only what it needs and showing only what it read.

## Limits

1. A panel that was never opened holds nothing of its own; it asks the door, if it reads at all, only once it stands.
2. A panel draws the snapshot it last read rather than a live stream, so its view can trail the running page.
