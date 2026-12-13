# write — architecture

## 1. Dependency boundaries

1. It owns only a call's face: the parameters and the two content words, and it hands every real file to the batch's file transaction for the snapshot and the landing.
2. It depends on the workspace for the target's resolution and the write lock the transaction takes, and on the session ledger for what a deletion leaves behind.
3. It depends on the audit for the batch's check and the queued commit, and on the language registry for the parser verdict and the coordinates it reports.
4. It never opens the target itself, and it never opens the database, reads a configuration file or writes a session row.

## 2. Internal flow

1. A call reads its own words first: a queued commit and a deletion never touch the disk as a file's text, so they are settled before anything is planned.
2. The remaining text has its macros filled from the batch's snapshots, then lands whole through the transaction's snapshot, lock and atomic rename, whatever the parser said.
3. The written file's shell goes to the batch's audit, and the text's coordinates ride the result's memo.

## 3. Must stay in step

1. The parser verdict is the language's one answer; a change to what a language reports reaches every writer of that language.
2. The audit's unit and the written file are one: the file is checked inside the crate that holds it, and one batch gives one check per crate.
3. The coordinates and the text that landed are one: the spans are numbered on the caller's own lines, and a reformat would move every one of them.
