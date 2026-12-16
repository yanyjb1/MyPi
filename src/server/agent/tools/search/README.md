# search

The `search` tool: one query against exactly one named source. It owns which source names a build offers, how a name is turned onto the path that answers it, and the shape one answer takes; it owns no source of its own and never merges the answers of several.

## 1. Design intent

1. One query, one source. Naming exactly one source keeps unrelated result sets out of one answer; a caller that wants several sources runs several calls.
2. Sources add themselves. Each source publishes its own name and this entry accepts whatever the build offers, so adding or dropping a source never edits the entry.
3. Every offered source is described. A model can only pick a source whose purpose it was told, so no name is offered without a phrase of what it is good for.
4. Work stays where it happens. A name whose source answers over a plain request is read in-house with no browser, and only a source that needs a rendered page asks the browser domain.
5. An answer is shaped once. Every source of a kind answers the same kind of item, is cleaned the same way and is rendered the same way, so a provider's protocol never reaches the caller. A picture is dropped before the answer if it is too small to be worth reading.

## 2. Deliberately not done

1. No call names several sources: a search naming no source is refused, because there is no sensible merge of unrelated result sets.
2. The entry keeps no index and no count of sources, so no source can be forgotten here and none is listed twice.
3. No source paginates, retries or reuses another's results: one query buys one batch, and widening a thin answer is the caller's business.

## 3. Known limits

1. What one source returns for one query is all a caller gets, so a narrow query stays narrow.
2. A source answered over a plain request may be handed a verification page instead of results, which it reports rather than solves.
3. A source that must read a record's full text before it can answer costs more than one that queries a plain index, and nothing here hides that.
4. A caption is cut to a single line, so a long description loses its tail.