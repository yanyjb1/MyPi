# image

The image side behind the search tool: one query against one picture source, returning captioned pictures already filtered to a usable size. It holds every in-house source that reads a plain-open HTTP index, and, only in a browser build, the one source that drives a browser tab through the browser domain.

## 1. Design intent

1. One query, one source per call, so unrelated providers never merge into one answer and the same small contract serves every provider.
2. A uniform answer shape across providers, so neither the dispatcher nor the search entry ever learns a provider's protocol.
3. Each source owns its own name and index; the description a model reads is published by the build, not the source, so adding a provider changes neither the dispatcher nor the entry.
4. Pictures are filtered to a usable size before the text is built, so unusable sizes are dropped early rather than handed to the model to judge.
5. A blocked read is cut by the turn's stop rather than polled, so a slow provider can never outlive the turn.

## 2. Deliberately not done

1. No source paginates or retries: one query buys one batch, and widening a thin answer is the caller's business.
2. No source caches or reuses another's results; every call is read fresh.
3. No source describes itself in prose or renders its own answer, because publishing and rendering are shared duties.

## 3. Known limits

1. Pictures smaller than a usable size are dropped after extra hits are requested, so a source that mostly returns thumbnails yields few results.
2. A source that must read a record's full text before it can find a picture is slower than one querying a plain index, and the difference is not hidden.
3. A caption is cut to a single line, so a long description loses its tail.
