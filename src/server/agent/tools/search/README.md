# search

The `search` tool entry: one query against exactly one provider. An `IMAGE:` source returns captioned pictures; a text engine, when the browser is built in, searches the web and merges pages. The four open image sources are read here with plain HTTP; Bing's image source and the text engines live in `src/browser`.

## 1. Design / Schema

1. `query` — always required; the text to search for.
2. `provider` — always required; an `IMAGE:` source (`IMAGE:wikimedia`, `IMAGE:openverse`, `IMAGE:europe_pmc`, `IMAGE:nasa`, and `IMAGE:bing` with the browser), or a text engine (`google`, `bing`, `baidu`, only with the browser).
3. `pages` — for a text engine, 1 by default; pages 1..=`pages`.
4. `limit` — for an image source, how many pictures to return, 8 by default.

One call names exactly one source, never several. A text search answers the engine, the page range, the count and a numbered hit list; an image search answers the source, the count, and one block per picture with its caption, file, page and true origin.

## 2. Design intent

- **One query, one source.** A search that names no provider is a question, and spreading it across sources would put unrelated result sets into one answer.
- **Pictures carry only what the model needs.** Each image is a cleaned caption, the file, the page it sits on and its true origin; sizes are filtered in the background so only plain captions and links reach the model.
- **A source lives where its work happens.** A picture source that is a plain HTTP API is read here with no browser; the one picture source and the text engines that drive a browser tab ask the browser domain instead.

## 3. Unresolved

Europe PMC fetches a paper's full text and its page, so it is the slowest image source.

## 4. Config fields

None at the tool layer.
