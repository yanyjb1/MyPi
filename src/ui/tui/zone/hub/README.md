# hub — the subagent panel

A read-only page over the sub-sessions one conversation spawned: a list of those children, and below it the blocks the chosen child wrote. It never becomes the child.

## 1. Scope

1. It owns only the listing of a conversation's children and the preview of one chosen child's blocks, drawn inside the shared page chassis like the other list pages.
2. It does not own the child's execution, the agent loop, or the meaning of a job; it reads what the outside reports and shows it.

## 2. Design intent

1. **Look, never enter.** Following a child would take the one connection off the conversation that child belongs to, and the whole conversation would go down with it.
2. **Structure first, blocks on demand.** One answer names every block id; a screen then costs one question for the blocks near the cursor not yet in hand.
3. **Two witnesses, one page.** The list is a fact about the outside and is refetched; the preview is a window into one child's rounds and grows only as the reader moves.
4. **The child is named when it is spawned.** An empty name falls back to its first message, exactly as the session picker does.
5. The list is refreshed on a clock only while a child runs or a preview is open; an idle page asks nothing.

## 3. Deliberately not done

1. A job's round trips are not shown here; the panel reads the child's own blocks only.
2. Stopping a running child takes effect on the panel at its next refresh, not at once.
