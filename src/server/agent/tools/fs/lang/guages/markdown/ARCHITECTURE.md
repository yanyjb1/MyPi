# markdown — architecture

What is here, what each file holds, who talks to whom. Current state only.

## Files

1. `mod.rs` — the language's registration: its name, suffixes, table, the note graph, the source flag and the stainer; no parser, checker or tests.
2. `outline.rs` — the line table: front matter, headings and their reach, fences, lists, quotes, HTML blocks, and the prose no other piece covers, one piece per paragraph; a heading is drawn into an outline and everything else is veiled.
3. `graph.rs` — the note graph: a reference read from a note's own text, the file it lands on, and the note graph's narration.
4. `highlight.rs` — the stainer: headings, quote and list marks, emphasis, links and inline code; a fenced body is handed to the registry, which asks the language the fence named.

## Relations

- Registered in `lang`'s language list; no tool names it.
- Answers the registry's contract: the line table, this language's own shape, and the note graph.
- The graph facts feed the module graph; the narration is this language's own.
- Reads file names through the shared loader's name index, which walks a root once per loader.

## Must stay in step

1. `graph.rs`'s reference scan and the sorter agree on what a fenced block is: a reference inside one is never read, so both use `outline.rs`'s fence rules.
2. A reference's landing file and the loader's name index: a name is a stem, and every stem match is its own edge, never one edge with several targets.