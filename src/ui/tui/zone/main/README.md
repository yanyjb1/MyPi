# main — the chat zone

## Responsibility boundary

This zone is the terminal's chat page: it hosts the three sub-zones that fill it, arbitrates the rows each occupies, and owns the event bus that lets them cooperate without naming one another. It does not reach outside the page except for the contract types it implements and the actions it forwards.

## Design intent

- One host, private children: the sub-zones never name each other; only this zone holds more than one of them.
- Events, not channels: children publish named events on a shared bus and hear the names they care about; this zone alone knows who is on the bus.
- Bottom-up rows: the editor sizes itself to its content, the desk freezes its height, and the transcript takes whatever remains.
- Claims from the consumer: the page's key table is assembled from what the children themselves declare, and an edit seats a completion hand on the same action frame, so its asks leave with the edit.
- Exits are data: a child reports what it cannot finish, and this zone turns it into a navigation request or a quit.

## Deliberately not done / known limits

- The gauge's denominator is one lookup per model, and a model that names no window leaves it saying `?` rather than a share.
- A terminal too small to fit the page is clamped rather than gracefully degraded.
