# webui js — architecture

## Dependencies

1. It may reach outward only to the bridge's web adapter over its socket protocol, the page shell's named templates and element ids, the browser's own APIs, and the panel registry it exposes to sibling panels.
2. It must never reach the server behind that adapter, must treat every wire frame as opaque, and must not touch another tab's socket or another region's private state.
3. Rendering never talks to the wire and the wire never touches the document; each stays on its own side of the shared state.

## Inside

1. A boot layer registers the side panels, wires every region's controls, and repaints by reason — the name a change gives the part of the page it moves.
2. A shared state hub is the single source of truth for the sessions, the active conversation, the open drawer, drafts and the remembered session, and it notifies watchers with a reason tag.
3. A wire client owns the tab's one socket, turns a region's action into a named request, and on each inbound frame updates the state hub and announces a reason; it never reads or writes the document.
4. A render layer turns data into DOM without any network of its own and without shared state beyond its private caches.
5. Regions read the hub, paint themselves and emit actions through the wire client; control flows one way, and only the region a reason names is rebuilt.
