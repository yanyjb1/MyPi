# reserved — the strip above the editor

## Responsibility boundary

This zone is a desk for temporary hands: at most one sits at a time, its height is frozen on arrival, and it leaves before another sits down. The hands it hosts are the completion popup, the usage panel and the memo panel, and none of them talks to the session directly. It does not render the editor or the page's other rows, and it holds no session state of its own.

## Design intent

- One seat: a second panel would fight the first for the row and the keys, so there is exactly one desk.
- A frozen height: the strip never grows or shrinks while a hand sits, so the editor and the transcript do not move under the reader.
- A hand is part of the input: it borrows the editor's keys and draws its own rows, and it asks the desk rather than the session.
- The word decides: the editor asks for a hand on every edit of a trigger word; only escaping keeps one word closed, and that is spent once the word changes.
- Names are asked on every hire: the completion hand holds the seat until its answer lands, so the popup opens with its height already fixed.
- The height counts the level, not the word: a completion locks the row count of the level it opened on and keeps it through later levels of the same completion.
- Data flows down: the desk owns the workspace and hands it to a hand; a hand never reads it from a global.
- Widest first, money last: the panel spends the width it is given before giving anything up, and the figure the reader wants is never what goes.

## Deliberately not done / known limits

- The completion popup's anchor column is only pushed after the first draw, so the first frame of a hire draws at the left edge.
- A failed name lookup leaves completion without model, profile or skill names until the next hire.
- A copy is sent as a terminal escape sequence and nothing confirms it; a terminal that refuses it leaves the note claiming a copy that never landed.
