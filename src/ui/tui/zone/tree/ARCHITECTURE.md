# tree — architecture

## 1. Boundaries

1. The parent app drives it only through the shared zone contract, the same surface every page implements.
2. It may cross into the page chassis and its picker for layout, filtering and the visible window, the action and key vocabulary, the language table, theme and text while drawing, and display-width measurement.
3. It must never touch other zones, the session, the socket, the database, the agent loop, or the terminal; it knows none of them.
4. It owns the meaning of its own keys and asks the picker only for the small moves a key implies; the picker in turn knows nothing of blocks, rounds, forks or the rewind.

## 2. Internal flow

The zone splits into four roles that pass the conversation's state along a one-way path.

1. The state holds the structural window, the fetched blocks joined on the block id, the projected picker (rows, filter words, cursor and visible window), and the flags describing how the page reads the conversation.
2. The projection joins structure and blocks into rows and computes each row's tree geometry; it is the only role that knows how a block becomes a line.
3. The renderer turns the current window into drawn lines through the shared chassis, reading the live palette on every draw.
4. The zone implementation speaks the shared contract: it claims keys, folds incoming frames (structure, blocks, config, terminal size) into the state and marks it stale, rebuilds the rows lazily, asks for the blocks the window shows, and turns an action into either an outcome or a memo note.

A draw rebuilds rows only when the state moved, refreshes the picker's filter and window, then hands the visible slice to the renderer. A focus leaves a memo note naming the block; a rewind asks the parent to cut everything up to the row.
