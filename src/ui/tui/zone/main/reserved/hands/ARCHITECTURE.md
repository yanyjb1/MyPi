# hands — architecture

## Dependencies

1. Allowed: the desk's hand contract and reply types, the shared styling types for accent and syntax, the shared name pools, and the drawing toolkit kept in this area.
2. Forbidden: the same upstream unknowns the desk excludes — session, socket, database, agent loop, history and picker zones; a hand reaches no global for data and works only from what the desk feeds it.

## Internal roles

1. A hand is built from three parts: a decoder that turns its raw answers into the hand's own view, a key handler for the keys it borrows, and a drawer that renders its rows.
2. A hand that resolves a deeper tree of candidates splits its decoding into a chooser of the current level and a holder of the live popup, with a separate drawer.
3. The shared toolkit places a block within the strip, lays its grid rows into aligned cells, and clips each cell to the strip width.

## Control flow

1. A hand turns the raw answers it is given into its own view; it never reads the workspace, session or any upstream source itself.
2. While seated, a hand claims only its declared keys, and any outcome leaves as a replacement reply the desk stores for the editor.
3. Drawing runs through the shared toolkit against the granted width; the hand returns finished lines and the desk places, pads and clamps them.
