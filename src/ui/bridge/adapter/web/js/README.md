# webui js

## Boundary

The browser-side script of the web page: it holds the page's live session state, follows one conversation over the web adapter's socket, and paints whichever region a change names. It does not own the page's markup, styling or default key bindings, and it never reaches past the wire into the server.

## Design intent

1. One reason, one repaint: every change names the part of the page it moves, and only that part is rebuilt; a burst of stream pieces is a single tail.
2. One-way flow is a deliberate trade: a region never pulls from the wire or blocks on a read, so a slow or stalled socket shows up as a late repaint rather than a frozen panel.
3. Plain modules, no framework: the page is a set of independent regions standing on one shared state.
4. One tab follows one conversation at a time and remembers it, opening a fresh draft when it remembers none.
5. Streaming is incremental: the growing tail is extended in place, never the whole transcript.

## Limits

1. Layout, colour, sizing and shortcut tables belong to the page shell and its stylesheets, and are not described here.
2. Side panels carry their own content and lifecycle; the page mounts whichever one the reader summons and knows nothing of what it holds.
3. The page trusts a frame's declared kind and name and does not re-derive meaning from the payload's shape.
