# tree — the block tree

A full-screen terminal page that navigates the blocks of one conversation, one block per row, drawn inside the shared page chassis. It owns only that projection and its cursor: it never resolves rounds, reads the transcript, or keeps conversation state beyond what a structural window and the fetched blocks tell it.

## 1. Design intent

- Structure plus content. The structural window lists which blocks exist and which round owns each; the blocks themselves carry what they say; the page joins the two on the block id and draws one row apiece.
- Blocks on demand. The page asks for the blocks its visible window shows and does not yet hold, as closed id ranges, one ask per screen, and remembers ranges already asked until the structure changes so a scroll never repeats a question.
- Rebuild lazily. A staleness flag rebuilds the rows once per change rather than every frame, keeping the cursor where the reader left it and landing it on the newest block the first time.
- A note, not a call. Focusing a block leaves its id in a handover memo for the parent to carry to the transcript, which owns the round lookup; the page never reaches across itself.
- One chassis for every page. The edge, head line, filter box, margins and key hints come from the shared page chassis; the page supplies only its own words — title, filter caption, placeholder, empty word and hints.

## 2. Deliberate limits

1. The projection draws a single fork; multi-fork layout exists in the geometry but has no data source, so only one branch is ever shown.
2. The filter matches only blocks the page already holds; a block whose contents have not arrived carries a placeholder for text, so it cannot be matched. This is deliberate — the page fetches a screen at a time and filters only what is on hand.
