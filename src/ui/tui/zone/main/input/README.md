# input — the editor at the bottom

## Responsibility boundary

This zone is the text box and the statusline above it: it turns keys into edits or intents, classifies a submitted line as a message or a command, follows one session's data to render its row, and declares the exits and the completion hand it cannot resolve itself. It does not talk to the session, the socket, or the picker, and it owns no panel or popup of its own.

## Design intent

- A pure input device: the editor does not know whether a panel or a popup exists.
- One key, one meaning: the key semantics are context-free; the state lives in the editor or in the armed timers.
- Exits are data: the zone declares what it cannot finish and the parent decides.
- A receipt is a done: the zone already knows what it sent, so the line it speaks is built from its own request and the receipt only says when.
- Status is state, notices are events: refusals and confirmations belong in the transcript, not in a standing row.
- The statusline is a table: adding a decoration is an entry, not a rewrite.
- Completion is a hand: the zone only signals a trigger word and the desk owns the candidates.
- Submission history is process-scoped: it survives a detach, and the ring is the only place a submitted line is kept.

## Deliberately not done / known limits

- The final meaning of clearing the draft is undecided.
- The gauge never hides: a window nobody named reads `?`, and the share waits for one.
- A terminal too small to fit the editor is clamped rather than gracefully degraded.
