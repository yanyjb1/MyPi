# html — architecture

## Dependency boundary

1. Allowed inward: the site-rule region shape from configuration, and the artifact writer that stores a control list too long to show inline.
2. Allowed outward: the address parser that resolves a relative address, the JSON reader that splits the scan's answer, and the error type for an answer that cannot be read.
3. Callers: a page read asks for the scan expression, reads its answer and hands the kept markup to the Markdown writer; the search providers read the same parsed tree for their own result cards.
4. Forbidden: this area knows nothing about tabs, pages, navigation, the driver or the front end.

## Internal flow

1. Kept markup is parsed once into one tree that can be walked down, up or across without re-reading the source; the tree is the only owner of parsed markup, and both the Markdown writer and the search providers ask it.
2. One decoder owns character references, so a reference means the same thing in text and in an attribute.
3. One global filter lists what no page is ever read for, and both halves of a read consult it before any site rule runs.
4. The page-side scan applies the site rule and answers the kept markup plus every control that survived; the control list is shown inline or written to a file, while the Markdown writer writes prose alone and never names a control.
