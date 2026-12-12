# input — the editor and the statusline

## Responsibility boundary

This zone is the editor and the statusline above it: the only place a key press becomes an edit, an intent, a submitted line, or a request the rest of the page resolves. It owns no panel or popup, and nothing outside it acts on the draft's text.

## Design intent

1. A pure input device: the editor behaves the same whether or not a panel or popup exists above it.
2. One key, one meaning: key semantics are context-free, and the state that gives them meaning lives in the editor and its timers, not in the key.
3. One row, two lives: a draft is the session row with nothing in it, so attaching, detaching and clearing all reduce to the same reset rather than a second box running beside the data.
4. Exits are data: what the zone cannot finish it declares, and the parent decides.
5. Status is state, notices are events: standing facts live in the statusline, while transient refusals and confirmations belong in the transcript.

## Deliberately not done / known limits

1. The editor is clamped when the terminal is too small rather than gracefully degraded.
2. A statusline fact whose source has not answered shows an unknown marker rather than disappearing.
3. Submission history lives only for the process and is never persisted.
