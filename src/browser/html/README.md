# html

The page as text: one read of a page's markup becomes a tree, and that tree becomes the Markdown a model reads.
This area is the only place a page's source is parsed and the only place Markdown is produced; it knows nothing about tabs, navigation or the browser's protocol.

## Design intent & principles

1. **A tree, not a slice.** Reading a page once and asking it many questions costs one parse, where re-slicing the source per question costs as many passes as there are questions.
2. **Its own parser.** A page arrives as a fragment a site rule already narrowed, so the tree repairs only the closers a real page omits, never the full repair rules of a document parser.
3. **The answer is prose.** Controls are named in a separate list built beside the prose, so the text a model reads carries no interactive furniture.
4. **Cheap over faithful.** Prose is read to be understood, not rendered back, which is why tables stay flat, ordered lists always count from one, and no spacing is padded to a column's width.
5. **CJK keeps its own gaps.** A line break between two CJK characters is layout rather than a word gap, so no space is invented there.

## Deliberate limits

1. The parser is written for pages rather than documents, so it knows the closers real pages omit, not every closer the specification allows.
2. A cell spanning several columns occupies one place in a row, because a flat line has no grid to place it in.
3. A page whose prose sits inside an element its own style hides is still read, since no style sheet is consulted.
