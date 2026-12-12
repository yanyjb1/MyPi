# input — architecture

## Dependencies

1. Allowed: the zone contract types, the shared action, accent and text-wrapping types, the display language, the desk hand types, and the filesystem and serialization used only to assemble a draft's preparation.
2. Forbidden: it must not know the history zone, the session, the socket, the database, the agent loop, the picker, or the tree.

## Internal roles

1. The host implements the zone contract and drives the parts; the parent reaches it only through the contract entry points.
2. The editor holds the text, cursor, undo and paste state and is the only part that mutates text; the key layer maps a context-free key to a single intent.
3. Routing classifies one submitted line as a message or a command, and a command answers with one outcome: a write, an exit, a hire, a picked profile, a prepared message, a refusal, or a hold.
4. One row is followed at a time and belongs to whichever id the zone shows — a draft or a session.
5. The statusline is a fixed-width row of decorations that only read the followed row, the pending queue mirrors its head into the server's single slot, and exits, hires and notices are handed up as pending data.

## Control flow

1. An action applies its intent, re-reads whether the cursor sits in a trigger word, and requests a completion hand for that frame; a hand's replacement is applied to the editor.
2. A submitted message opens a turn or joins the queue; a write that needs no receipt applies as it leaves, while a write that waits for one speaks only when an errorless answer returns.
3. Rows are laid in render; every model change and every request happens in a tick or on an action.
