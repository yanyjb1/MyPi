# main — architecture

## Dependencies

- Allowed: the zone contract types, the shared action and accent types, and the three sub-zones it owns directly as private parts.
- Forbidden: it must not know the app, the session, the socket, the database, the agent loop, the picker, or the tree; those live above or beside it.

## Internal roles

- The host holds the three sub-zones, implements the zone contract, and drives every entry point: events, actions, ticks and render.
- The bus is one shared vocabulary of named events: each part publishes into its own queue, and a flush hands each event to the other parts until the queue drains; a publisher never hears its own event, and a shout raised mid-delivery joins the same queue.
- The arbiter divides the terminal from the bottom: the editor asks for its content height, the desk freezes its height, a gap row is reserved, and the transcript takes the rest; it re-arbitrates once the desk settles and broadcasts only when the numbers move.
- The seats merge the children's declared key claims into one ordered table; a hand lent at runtime is seated ahead of the static claims.
- Exits are converted into navigation requests or a quit, and a disconnected frame becomes a quit.

## Control flow

- Events and actions both end in a bus flush; a tick advances the statusline clock, arbitrates rows, seats a pending hand, and folds the children's revisions into one number the app compares.
- Render calls each child in row order and only lays rows; every model change and every request happens in a tick or on an action.
