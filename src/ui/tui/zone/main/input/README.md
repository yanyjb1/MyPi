# input — the editor, the statusline, and the hook

## Responsibility boundary

This zone is the editor and the statusline above it: the only place a key press becomes an edit, an intent, a submitted line, or a request the rest of the page resolves. It also watches the busy/focus pair and answers each turn with a configured one-shot command, a side effect that never touches the draft. It owns no panel or popup, and nothing outside it acts on the draft's text.

## Design intent

1. A pure input device: key semantics are context-free and the editor behaves the same whether or not a panel or popup sits above it; the state that gives a key meaning lives in the editor and its timers, not in the key.
2. One row, two lives: a draft is the session row with nothing in it, so attaching, detaching and clearing all reduce to the same reset rather than a second box running beside the data.
3. Exits are data: what the zone cannot finish it declares, and the parent decides.
4. Status is state, notices are events: standing facts live in the statusline, while transient refusals and confirmations belong in the transcript.
5. Turns are edges, configured not coded: the busy/focus pair fires its hook only when it changes and never on a repeated frame, and which command runs is data read from an external file, a project one overriding the global.

## Deliberately not done / known limits

1. The editor is clamped when the terminal is too small rather than gracefully degraded.
2. A statusline fact whose source has not answered shows an unknown marker rather than disappearing.
3. Submission history lives only for the process and is never persisted.
4. A hook command runs detached: the zone never waits for it or learns whether it succeeded.
