# grep

The `grep` tool: one query over every source tree the workspace's languages claim, answered as text.

## 1. Design / Schema

- A tree is rooted at one directory, and there are at most two: the session's own directory, and — only when `scope` names a path under the system temp dir — the first-level directory under the temp dir that path sits in. Below the session's root a directory belongs to the tree when its name is one a language claims for source (`src`, `examples`, `cmd`, `internal`, `pkg`, `packages`) or when it holds a file some sorter reads, so a home directory never explodes; below a temp-dir root every name is taken as it comes, since that tree is not the session's to lay out, and nesting goes on. Junk (`target`, `node_modules`, dot entries) ends the walk under either root. A root lists its own files; nothing above a root is searched. Only files a sorter claims are read, and a file over 4 MiB is skipped.
- Parameters, in index order:
  - `query` — always; the literal text to find, or the pattern when `regex` is on. A pattern that does not compile is refused with the regex engine's own position and a reminder that `regex` is off by default.
  - `regex` — default false; parse `query` as a pattern instead of text.
  - `scope` — paths named from the session's directory or from the temp dir's first-level directory; a directory, a file a sorter claims, or a pattern over a directory's remaining segments (`*` within one segment, `?` one character, `[...]` a character set, `**` across segments). An entry's literal part locates a directory, and its pattern filters what the sorter already walked there; a pattern with no directory before it starts at the session's directory. Omitted, the session's tree alone and never the temp dir. An entry that is missing, names no readable file, stands outside every tree, or names a file where a pattern follows is skipped while the rest still run, and the answer ends with one `[scope]` line per such entry naming the reason.
  - `lavish` — default false; the whole answer is drawn one tier denser: tier 3 as 2, tier 2 as 1.
- Structure comes from the language sorter (`fs/lang`), the same table `read`, `splice` and `edit`
  read: comments and literals blanked, braces paired, head words recognized. Each line carries a
  stamp, the shape it reads by, and the line it names. A Markdown document is read by its own
  grammar: headings, fences, lists, quotes, and the prose under a heading, one piece per paragraph. Nothing here knows a language's own words.
- A hit is a line. Every matching line counts once, whatever it holds — comment, literal, prose —
  and several matches inside one line are still one hit.
- A drawn line goes through the same mask `read` uses: a base64 image payload past 512 characters
  with an image's magic prints as `base64: N KiB masked`, and the line's other text stays. A run of
  equal-width payload lines folds into one line and the lines under it are not drawn, so a payload a
  notebook carries shows as the gap it occupies. It is a printing fact alone — the stamp keeps the
  file's own text, so `splice` still holds its licence.
- An item is the drawn unit. A hit takes the innermost piece holding it, a span landing inside an item joins it, and a later span that swallows it widens it to that outer piece. So an item is the smallest piece holding its run of nested hits, and pieces that merely stand side by side never merge. A hit no piece holds is its own one-line item. Every hit belongs to exactly one item. Every piece counts, drawn into an outline or veiled alike: a paragraph a sorter veils still closes a hit on it.
- The answer opens with two header lines: the counts, mode and tier, then what it searched, each path followed by the root it was read against — `. in ./` when the call named no scope, `src/server in ./` for a scope entry in the session's tree, `/tmp/dependency/src/main.rs in /tmp/dependency` for one under the temp dir — or `==> N paths, M used: …` before the same list, so the footer's skips have a denominator. The sections the language's own relation index fills follow, in that language's own words, then the items.
- Tiers are judged by the answer's item count, against `deepMax` and `foldMax`:
  - Tier 1 — up to `deepMax` items: every line of every item, whole, whatever their length. Only
    key lines and hit lines carry a number; each block opens with `path:line` and an `in:`
    breadcrumb of the pieces above it.
  - Tier 2 — up to `foldMax` items: the skeleton. Each item's ancestors' head lines, once per file,
    then only the key lines and hit lines inside the item; the item's own head row ends with
    `..close`, so both ends of a splice are on the page. A piece that holds no hit is not drawn at
    all — no fold row, no count, nothing.
  - Tier 3 — past `foldMax`: per-file summary (widest first) within a 500-row room, showing each matched file's item count, its hit lines, and each hit's enclosing item header line (when inside an open/close piece). The room covers those rows alone: the header and the relation block never charge it.
- The footer follows the body one blank line down, in this order: `DOWNSHIFTED: …` while the answer
  is coarser than tier 1, `[+N more files]` when the census left files out, then one `[scope]` line
  per scope entry that could not be used.
- `lavish` raises the whole answer one tier and never mixes two densities; tier 1 is already the
  finest and stays. With `lavish` on, the footer names the one move left: `DOWNSHIFTED: narrow
  down the \`scope\`.`
- Every file whose lines an answer showed is stamped as read — line count and content hash — so
  `splice` works on it without a second `read`.
- The front door does not measure a grep answer. Tiers 1 and 2 draw every line they pick whole,
  never truncated; tier 3 carries its own 500-row room, and that is the only cap the tool knows.
- What it does not read: anything generated by a macro, an include, a path attribute, or a derive.
  A hit inside such code is still a hit; only its breadcrumb is coarser.

### The memo

An answer that showed a sorted file's lines carries `{"spans": [{"path": ..., "spans": [[line, from, to, ink]]}]}`: one entry per file, each span on a line the answer drew, numbered by that file's own 1-based lines, its two edges in UTF-16 units and half-open. The header, the relation sections, the census and the footer carry no spans, and a file whose language knows no syntax contributes no entry at all.

## 2. Design intent

- **Two roots at most.** The session's own directory is always one; the temp dir contributes one root only when the call names a path inside it, and then only that path's first-level directory. A call that never mentions the temp dir never reads it.
- **A pattern narrows, it never walks.** An entry's pattern only filters the file list the sorter already walked under the entry's literal directory, so a scope adds no second look at the disk. A bare pattern starts at the session's directory, which is the same file list a call naming no scope reads.
- **The sorter answers the structure, the tool answers the showing.** All caps, folding and prose
  live here; `fs/lang` never learns how grep draws.
- **A number is a line a splice may name.** Only key lines and hit lines are numbered, so a number
  fed back to `splice` or `edit` always lands on a line those tools name.
- **The item is the unit of everything.** Counting, drawing and folding all speak in items: one hit
  line and a whole function are each one item, and a file's item count is what the tiers weigh.
- **Density is the only dial.** Tier 1 and 2 never cut for length; tier 3 is counts alone, and its
  500-row room is the one budget in the tool.
- **A prompt that names the next move.** The footer calls the answer downshifted only while a move
  is still open: it offers `lavish` until the answer already has it, and narrowing otherwise.
- **The header explains the footer.** The scope line states how many paths went in, so the footer's
  per-path skips read as a remainder, not as a mystery.

## 3. Unresolved

None.

## 4. Config fields

- `config.server.agent.tools.grep.deepMax` — 6: items a tier 1 answer hands over whole.
- `config.server.agent.tools.grep.foldMax` — 25: items a tier 2 answer sketches before the rest
  folds to per-file counts.

