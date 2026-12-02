# web — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

| file | holds |
|---|---|
| `mod.rs` | the language's registration: its name, the four suffixes, the outline dispatch, the stainer dispatch, and the fields of the registry's contract |
| `outline/` | the sorters: `mod.rs` dispatches on the kind a suffix names and answers the shape a line reads by; `html.rs` reads a page's tags, the elements that own a piece, the id-carrying tags, the stylesheets and scripts the page pulls in, and the line ranges of its `<script>` and `<style>` blocks; `css.rs` reads comments and strings, the rule and at-rule blocks, its imports and its selectors; `js.rs` reads comments, literals, templates and regular expressions, the lines that carry code of their own, its declarations, class methods and control blocks, its imports and its exports |
| `highlight/` | the stainer: `mod.rs` holds the walk the three readers share, and `html.rs`, `css.rs` and `js.rs` each read the kind their own suffix names |
| `parse.rs` | the parser: one `biome` round trip on a text handed over on stdin, the switch that starts the formatter of that kind, the one configuration standing above the file, the one position it names when the text does not parse, and where the binary is looked up |
| `format.rs` | the commit's own round trip, on the same binary, with no switch of its own |
| `symbols.rs` | the symbol index: one DOM anchor read from all three kinds, a class member, a lone name |
| `graph.rs` | the module graph: the page root, one file per unit, the edges a page, a stylesheet and a script write, and the module view's narration, with a missing target marked where it stands |
| `check.rs` | the checker: the page root, biome's lint report under that same configuration, and the word for a pass that read none of the written files |

## Relations

- Registered in `lang`'s language list; no tool names it.
- Uses the shared process gate for its parser, its checker and its format.
- Answers the registry's contract: the line table, the language's own shape, symbols, the graph, the parser, the formatter and the checker. It names no tests.
- The module graph is the language's own; the narration is too.
- The sorters are reached through `outline` alone: a page, a stylesheet and a script each keep their scan to themselves, and `graph.rs` and `symbols.rs` read them through that one door.
- The parser and the commit share one round trip in `parse.rs`; the switch that starts a formatter is the parser's argument alone.

## Must stay in step

1. The four suffixes are one language. Splitting a kind into a language of its own ends the three-way anchor index, whatever else it may buy.
2. A page's root is the nearest ancestor serving `index.html` or `index.htm`; the graph's up walk and the checker's unit both read it from `graph.rs`, never from a second rule.
3. Every tag the sorter pairs must close in the table it builds; a page that never closes an element owns the rest of the file, and no other piece may claim those lines.
4. The four suffixes are the four names biome reads a kind from, so a file is handed over under its own name; the parser names the kind's formatter switch, and the checker and the formatter keep the repository's own answer. A file is read under the one configuration standing above it, and a path that configuration excludes is said aloud, never counted as a pass.