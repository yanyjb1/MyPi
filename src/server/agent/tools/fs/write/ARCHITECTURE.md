# write — architecture

## 1. Dependency boundaries

1. Depends on the language registry for the parser verdict and for the coordinates of the text it wrote; a deletion and a queued commit carry no coordinates.
2. Depends on the process gate for the parser and checker processes and for the group a stop kills.
3. Depends on the workspace for the licensed zones, the per-path write lock and atomic writes; it never opens the target itself.
4. Depends on git for the two ledger questions: whether a file was tracked, and whether the user's own uncommitted work already sat in it.
5. Hands whatever it wrote to the batch's audit like every written call; the diagnostics land under the answer as a source seam, once.

## 2. Internal flow

1. A call reads its own words first: a queued commit and a deletion never touch the disk as a file's text, so they are settled before any parser runs.
2. The remaining text is judged by its language's parser, then written whole through the workspace's lock and atomic rename.
3. The written file's shell goes to the batch's audit, and the text's coordinates ride the result's memo.

## 3. Must stay in step

1. The parser verdict is the language's one answer; a change to what a language reports reaches every writer of that language.
2. The audit's unit and the written file are one: the file is checked inside the crate that holds it, and one batch gives one check per crate.
3. The write lock and the atomic rename belong to the workspace; this tool never opens the target directly.
4. The coordinates and the text that landed are one: the spans are numbered on the caller's own lines, and a reformat would move every one of them.
