# main — architecture

## Dependencies

1. Allowed: the zone contract types, the shared action and accent types, and the sub-zones it owns directly as private parts.
2. Forbidden: it must not know the app, the session, the socket, the database, the agent loop, the picker, or the tree; those live above or beside it.

## Internal roles

1. The host holds the sub-zones, implements the zone contract, and drives every entry point: events, actions, ticks and render.
2. The bus is one shared vocabulary of named events: each part publishes into its own queue, and a flush hands each event to the other parts until the queue drains; a publisher never hears its own event, and a shout raised mid-delivery joins the same queue.
3. The arbiter divides the terminal from the bottom: the editor asks for its content height, the desk freezes its height, a gap row is reserved, and the transcript takes the rest; it re-arbitrates once the desk settles and broadcasts only when the numbers move.
4. The seats merge the children's declared key claims into one ordered table; a hand lent at runtime is seated ahead of the static claims.
5. Exits are converted into navigation requests or a quit, and a disconnected frame becomes a quit.

## Control flow

1. Events and actions both end in a bus flush; a tick advances each child, arbitrates rows, seats a pending hand, and folds the children's revisions into one number the app compares.
2. Render calls each child in row order and only lays rows; every model change and every request happens in a tick or on an action.
