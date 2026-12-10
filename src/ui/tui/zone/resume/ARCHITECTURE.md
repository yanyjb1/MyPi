# resume — architecture

## 1. Dependency boundary

1. Inward: the zone contract and nothing else — the kinds it hears, the claims it makes, the size, the outcome, and the shared post box.
2. Outward: the shared page chassis and its list column for the frame and the reader's position, the action vocabulary for what a key means, the text and theme helpers for a body row and its inks, and the display text layer for the words it says.
3. Forbidden: other zones, the live conversation, the socket, the database, the agent loop and the terminal. What a key means is decided here; the list column only performs the small moves a key implies.
4. Callers: the app alone, through the zone surface.

## 2. Inside

1. The page holds the stored list, the scope it is read under, the row whose deletion is armed, the last refusal, and the server's opening word, which it keeps until the page is left.
2. The list is refetched on entry and on every scope change, because it is a fact about the outside that no snapshot can be trusted to hold.
3. Matching narrows what is visible and never reorders or rewrites the rows, so a filtered list keeps the order the store gave it.
4. A deletion is armed on one press and confirmed on the next; any other key disarms it, and an armed row and a refusal are both said on that row's own block.
5. The body is counted in physical rows rather than in rows of the list, because a block may be cut part-way, so the list column's own scroll settling is not used here.