# input — architecture

## Dependencies

1. Allowed: the zone contract types, the shared action, accent and text-wrapping types, the display language, the desk hand types a command turns into, the filesystem and serialization used to ready a draft, and the platform for locating the hook rules and spawning a detached command.
2. Forbidden: it must not know the history zone, the session, the socket, the database, the agent loop, the picker, or the tree.

## Internal roles

1. The host implements the zone contract, holds the parts, and drives every entry point; the parent reaches it only through the contract.
2. The editor is the sole mutator of the text and holds cursor, undo and paste state; a context-free key maps to one intent that the editor applies, and a completion hand replaces a range on the same action frame.
3. Routing classifies one submitted line as a message or a command, and a command answers with exactly one outcome — a write, an exit, a hire, a picked profile, a prepared message, a refusal, or a hold — that the zone hands up or applies.
4. One row is followed at a time: the statusline, the submit waiting state and the outgoing queue all read or mirror that single row, and exits, hires and notices leave as pending data.
5. The hook holds the configured turn rules and the last busy/focus pair, and runs the matching command once whenever the pair changes.

## Control flow

1. An action applies its intent, re-reads whether the cursor sits in a trigger word, and requests a completion hand for that frame; a returned replacement is applied to the editor.
2. A submitted message opens a turn or joins the outgoing queue; a write that needs no receipt applies as it leaves, while one that waits speaks only when an errorless answer returns.
3. Rows are laid only in render; every model change and every request happens in a tick or on an action.
4. Every model change ends at one revision bump, where the busy/focus pair is compared to its last value and a change fires the rules whose turn just happened and whose condition still holds.
