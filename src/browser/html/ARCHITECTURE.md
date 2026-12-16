# html — architecture

## Dependency boundary

1. Allowed inward: the site-rule region shape handed in as a value by the caller, the artifact writer that stores a control list too long to show inline, and the platform's HTML tree and text folding that the Markdown walk reads.
2. Allowed outward: the address library that resolves a relative address against the page, the JSON reader that splits the scan's answer, and the error type for an answer that cannot be read.
3. Forbidden: this area knows nothing of tabs, pages, navigation, the driver, the session or the front end; it is handed markup and an address and answers text.

## Internal flow

1. The scan side applies the global filter, then the site rule, and answers the kept markup together with every control that survived; the prose it measures and the controls it lists always describe the same kept DOM.
2. The control list is shown inline when short and written whole to a file when not, while the Markdown walk writes prose alone and never names a control.
3. The Markdown walk reads the platform's parsed tree once and turns it into prose, resolving each relative address against the page it was handed.
4. The global filter is consulted before any site rule runs, so a subtree dropped there never reaches either half.