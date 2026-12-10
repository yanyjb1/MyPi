# input — architecture

## Dependencies

- Allowed: the zone contract types, the shared action and accent types, the text wrapping helper, the display language, the desk hand types, and the filesystem and serialization used only to build the workspace preparation.
- Forbidden: it must not know the history zone, the session, the socket, the database, the agent loop, the picker, or the tree.

## Internal roles

- The host implements the contract entry points and drives the parts; the parent reaches it only through those entry points for events, actions, heights, keys and rendering.
- The editor holds the text, cursor, undo and paste store, and the submission ring; it is the only part that mutates text.
- The key layer maps a context-free key to one intent, and the claims table is exactly the set of keys that layer handles.
- Routing classifies one submitted line as a message or a command; each command answers with a single outcome: a write and its notice, an exit, a hire, a picked profile, a prepared message, a refusal, or a hold that leaves the line in place.
- The followed-data row belongs to one id (a draft or a session); attaching turns the row over to that id and asks for its metadata, and detaching returns it to the draft.
- The pending queue mirrors its head into the server's single slot and hands a refused head back into the box.
- The statusline is a fixed-width row assembled from decorations that read the followed-data row and never act.
- Exits, the completion hire and notices are handed up as pending data; nothing here calls the session directly.

## Control flow

- An action applies its intent, re-reads whether the cursor sits in a trigger word, and requests a completion hand for that frame; a hand's replacement is applied to the editor.
- A submitted message opens a turn or joins the queue; metadata writes apply the moment they leave, while writes that wait for a receipt speak only when an answer without error returns.
- Rows are laid in render; every model change and every request happens in a tick or on an action.
