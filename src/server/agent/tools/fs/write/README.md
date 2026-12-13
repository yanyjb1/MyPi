# write

`write` replaces a whole file and refuses nothing: it judges the text but withholds nothing, so what lands is always what the caller sent. It answers two other words instead of a file's text — a deletion and a queued commit — where no shell could have done them.

## 1. Design intent

1. Whole-file replacement is unconditional: a caller that knows the whole file needs no anchor, only the full text.
2. Nothing is withheld: a parse failure is reported, but the text still lands, because the batch's check is the real verdict.
3. Nothing is laid out: the tool never reformats, so every line number the caller is about to use stays where it was.
4. A macro may reach another file and take lines out of it, while a whole-file write has no file of its own to name, so a bare macro stands as the text it was written as.
5. The payload is one file, not a batch: a single write is large enough that batching would only move the same bytes into one argument.

## 2. Deliberate non-goals and known limits

1. It never judges whether the new text is an improvement; a whole-file overwrite is the caller's decision, not a repair.
2. In a session that can run no command, one content word and one root path carry non-file meanings — a deletion and a queued commit — and both revert to literal files once a shell is present.
