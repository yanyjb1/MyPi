# reserved — the strip above the editor

## Responsibility boundary

This zone is a desk for temporary hands: at most one sits at a time, its height is frozen on arrival, and it leaves before another takes the seat. It never renders the editor or the page's other rows, and it holds no authoritative session state.

## Design intent

1. One seat: a second panel would fight the first for the row and the keys, so there is exactly one desk.
2. A frozen height: the strip never grows or shrinks while a hand sits, so the editor and transcript do not move under the reader.
3. A hand is part of the input: it borrows the editor's keys and draws its own rows, and it asks the desk rather than the session.
4. The word decides: the editor asks for a hand whenever a trigger word is edited, and the hand holds the seat until its answer lands so it opens with its height already fixed.
5. Data flows down: the desk owns the workspace and hands it to a hand, which never reads it from a global.

## Deliberately not done / known limits

1. A hand asking for more rows than the strip allows is clamped to the zone's ceiling.
