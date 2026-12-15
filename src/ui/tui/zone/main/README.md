# main — the chat zone

## Responsibility boundary

This zone is the terminal's chat page: it hosts the sub-zones that fill it, arbitrates the rows each occupies, and owns the event bus that lets them cooperate without naming one another. It does not reach outside the page except for the contract types it implements and the actions it forwards.

## Design intent

1. One host, private children: the sub-zones never name each other; only this zone holds more than one of them.
2. Bottom-up rows: the page seats its children from the bottom, each taking the height it declares, with the flexible one absorbing the remainder.
3. Claims from the consumer: the page's key table is assembled from what the children themselves declare, and an edit seats a completion hand on the same action frame so its asks leave with the edit.
4. Exits are data: a child reports what it cannot finish, and this zone turns it into a navigation request or a quit.

## Deliberately not done / known limits

1. A terminal too small to fit the page is clamped rather than gracefully degraded.
