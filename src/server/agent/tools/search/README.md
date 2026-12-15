# search

The `search` tool entry runs one query against exactly one named source: an `IMAGE:` source returns captioned pictures, and a text engine, present only in a browser build, searches the web and merges pages. Open image sources are read in-house over plain HTTP, while every tab-driven source and text engine is delegated to the browser domain.

## 1. Design intent

1. One query, one source. Naming exactly one provider keeps unrelated result sets out of one answer, and a question that wants several sources is the caller's business rather than a hidden fan-out.
2. Sources add themselves. Each build publishes the source names it carries and this entry accepts whatever any build offers, so adding or dropping a source never edits this entry.
3. Every offered source is described. A model can only pick a source whose purpose it was told, so the build's description gives each source a short phrase of what it is good for.
4. Work stays where it happens. An image source that is a plain HTTP API is served in-house with no browser; a tab-driven image source and the text engines ask the browser domain instead.

## 2. Deliberately not done

1. No call names several sources: a search naming no provider is refused, because there is no sensible merge of unrelated result sets.
2. The entry keeps no index and no count of sources, so no source can be forgotten here and none listed twice.
3. No source paginates or retries: one query buys one batch, and widening a thin answer is the caller's business.

## 3. Known limits

1. What one source returns for one query is all a caller gets, so a narrow query stays narrow.
2. A source that reads a record's full text before it can find a picture costs more than one querying a plain index, and nothing here hides that.
