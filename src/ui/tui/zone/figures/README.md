# figures — the conversation's pictures

A full-screen page over one conversation: it collects the pictures the assistant wrote, reads them when they are first wanted, and paints the chosen one at full size inside the shared page frame. It asks the session for the conversation's blocks to reach every picture, but it never draws the transcript itself, holds no other zone's state, and never becomes the conversation.

## 1. Design intent

1. One picture, whole. A single picture fills the room its frame grants; the reader pages between pictures rather than scanning a grid.
2. Read late, read once. A picture is read from disk or the web only when first wanted, on a reader thread that starts with that first want; the terminal's own image ability is probed only when a picture is first about to be drawn.
3. A bounded hand. Only the few newest decoded pictures are held; the oldest leaves before the cache grows with the whole conversation.
4. Say what is happening. While a picture is loading, cannot be read, or the conversation holds none, the body speaks in the picture's place.

## 2. Deliberately not done

1. It reads only the assistant's own text, both its fenced picture block and the inline picture links in prose; pictures in other roles are ignored.
2. One picture at a time only; no grid, filmstrip or side-by-side comparison.
3. A picture that failed to read is remembered as failed and not retried while it stays in hand.
4. No zoom, pan or rotation beyond fitting the picture inside the cells it was granted.
