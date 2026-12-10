# search

The `search` tool entry: one query against exactly one source. An `IMAGE:` source answers captioned pictures; a text engine, present only in a browser build, searches the web and merges pages. Pictures from sources that are plain open HTTP APIs are read here directly, while anything that drives a browser tab belongs to the browser domain.

## 1. Design intent

1. **One query, one source.** Naming exactly one provider keeps unrelated result sets out of one answer, and a question that wants several sources is the caller's business rather than a hidden fan-out.
2. **Sources add themselves.** Each build's sources publish their own names — the open image side its own, the browser its own — and the accepted set is those names laid end to end, so adding or dropping a source never edits this entry.
3. **Every offered source is described.** A model can only pick a source whose purpose it was told, so one description follows the build and gives each source a short phrase of what it is good for.
4. **A source lives where its work happens.** A picture source that is a plain HTTP API is read here with no browser; the general web image source and the text engines ask the browser domain instead.
5. **Pictures carry only what the model needs.** Each hit is a cleaned caption, its file, the page it sits on and its true origin, because unusable sizes are dropped before the text is built rather than handed on to be judged.

## 2. Deliberately not done

1. No call names several sources: a search that names no provider is refused, because there is no sensible merge of unrelated result sets.
2. The entry keeps no index of sources and no count of them, so no source can be forgotten here and none listed twice.
3. No source paginates or retries: one query buys one batch, and widening a thin answer is left to the caller.

## 3. Known limits

1. What one source returns for one query is all a caller gets, so a narrow query stays narrow.
2. A source that reads a record's full text before it can find a picture costs more than one querying a plain index, and nothing here hides that difference.