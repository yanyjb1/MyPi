# html

The page as text: one read of a page's markup becomes a tree, and that tree becomes the Markdown a model reads.
This area is the only place a page's source is parsed, and the only place Markdown is produced; it knows nothing about tabs, navigation or the browser's protocol.

## 1. Design / Schema

### One tree, queried

`tree::parse` answers a `Dom`: a flat vector of nodes, each element naming its children and its parent, so a walk goes down, up or across without re-reading the source.

1. A tag this parser is not told about is an element like any other, and its content is read.
2. The closers a source omits are closed for it: a block-level start closes an open `p`, and `li`, `dt`/`dd`, `option`, `tr`, `td`/`th` close their own kind.
3. A raw-text element (`script`, `style`, `textarea`, `title`, `xmp`) holds text, not markup, so its content is read up to its own closing tag rather than parsed.
4. Character references are decoded where they are read, whether they stand in text or in an attribute, and the table is `platform::entities::decode`.
5. `collapse` answers what a reader sees of a subtree: whitespace runs become one space, except between two CJK characters, where a source's line break is layout rather than a word gap.

### One shape of prose

`markdown::html_to_markdown` walks the tree and writes the page's prose.

1. Blocks are separated by one blank line and never by two, and nothing leads the answer.
2. A list is a marker per item, two spaces per level, and `1.` for every ordered item, because the number is the page's business, not the reader's.
3. A table is one line per row with its cells joined by ` | `, its own caption above them, and a `|` inside a cell escaped. The table syntax of Markdown is not written, because it costs tokens and most pages write spans it cannot hold.
4. An image answers its alt text when its address is inline, and its address when the page has one; the address a lazy page keeps beside its placeholder is followed, and a set of candidates answers the sharpest.
5. A link keeps the marking of its label, so a bold phrase in a link stays bold, and it names its title when the page gives one.
6. A relative address is answered whole, resolved against the address of the page it was read from.
7. A code block names the language its page named, and its fence outlasts every run of backticks the code holds.
8. A control (`input`, `select`, `textarea`) writes nothing, and a `button`, `label` or `summary` writes the words it shows.

### Depth

A page can nest deeper than the call stack holds, so both walks stop structuring at `DEPTH` and write a deep node's text alone.

## 2. Design intent

- **A tree, not a slice.** Reading a page once and asking it many questions costs one parse, where slicing the source per question costs as many passes as there are questions.
- **Its own parser.** A browser's page arrives as a fragment that a site rule already narrowed, so the tree needs only the closers a source omits, never the full repair rules of a document parser.
- **The answer is prose.** Controls are named elsewhere, in a list built beside the prose, so the text a model reads carries no interactive furniture.
- **Cheap over faithful.** A page's prose is read to be understood, not rendered back, which is why tables stay flat, order is always one, and no spacing is padded to a column's width.
- **CJK keeps its own gaps.** A line break between two Chinese characters is layout, not a word gap, so no space is invented there.

## 3. Unresolved

- The parser is written for pages rather than for documents, so the closers it knows are the ones a page omits in practice, not all of the ones the specification allows.
- A cell spanning several columns occupies one place in a row, because a flat line has no grid to place it in.
- A page whose prose is inside an element its own style hides is still read, since no style sheet is consulted.