# html — architecture

What is here, what each file holds, and who talks to whom; current state only.

## Files

- `mod.rs` — declares the modules and exports `expression`, `scan` and `html_to_markdown`.
- `tree.rs` — the HTML reader: one document as a tree, with the closers a source omits closed for it, and the questions a walk asks of it.
- `entities.rs` — the character references a page's text and attributes carry, decoded into the characters they name.
- `filter.rs` — the global filter: the subtrees and class tokens no page is read for, whatever site it came from.
- `markdown.rs` — the tree as Markdown: what a page's kept prose reads like.
- `control.rs` — `expression` hands the scan its regions and global filter, `scan` reads its answer, `section` writes the control list.
- `control.js` — the scan itself, compiled in: the global filter, then one site rule, answering the kept HTML and every control that survived in it.

## What it talks to

- **`server::config::rules`**: `Part`, the site rule's region shape, and nothing else.
- **`browser::artifact`**: where a control list too long to show inline is written.
- **Crates**: `url` for the address a relative one is resolved against, `serde_json` for the scan's two halves, `anyhow` for an answer that cannot be read.
- **Who calls it**: `ops::read`, which asks for the scan expression, reads its answer, and hands the kept HTML to the Markdown writer.
- **Knows nothing about**: tabs, pages, navigation, the driver, the front end.

## Inside

```text
ops::read
  → expression(regions) ──→ eval in the page ──→ scan(answer)
  → html_to_markdown(kept html, page address) ─→ tree::parse ─→ Writer → prose
  → scan::section(site) ──→ the operable list, inline or written to a file
```

- `tree` is the only owner of parsed markup, and `markdown` asks it rather than reading the source; the search providers read the same tree for their own cards.
- `entities` is the only decoder, so a reference means one thing in text and in an attribute.
- `filter` is the only list of what no page is read for, and both halves of a read consult it.
- `markdown` writes prose alone: it never names a control, adds no section and returns no error.