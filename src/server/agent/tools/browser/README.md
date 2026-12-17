# browser

The `browser` tool entry: it maps one call's three positional fields onto one browser-domain operation and owns nothing of the browser itself, because the browser, its tabs and the text a model reads all belong to the browser domain, so this entry is only the model's verb over it.

## 1. Design intent

1. A verb, not a browser. This entry maps arguments; the domain decides when a browser starts, how many tabs exist and when they are reclaimed.
2. Three fields, one call. Every operation arrives through the same three positional fields, so no operation-specific switch and no unused field sits in the schema to mislead the model.
3. Optional at build time. The tool exists only when the browser is compiled in, because the browser stack is the crate's largest dependency.
4. One work tab. This tool drives only the session's work tab; search runs over plain requests and touches no tab, so no two operations steer one page.

## 2. Boundaries

1. It passes the session, the launch setup and the site rules through to the domain as values, and reads no configuration file of its own.
2. It carries no browser behaviour and no output shape; both belong to the domain, and a rename of an operation happens on both sides at once.
3. An `eval` call returns its script's own coordinates as a memo beside the page's reply, because a script has code to paint; no other operation carries a memo, because a page, a click and a screenshot have none.
