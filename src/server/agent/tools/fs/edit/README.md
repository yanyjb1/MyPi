# edit

`edit` replaces one unique run of exact text in a file a call has already read: the caller quotes what it changes, and a run that is not exactly one place is refused rather than written where the caller did not mean.

## 1. Design intent

1. **One unique run.** The caller quotes the text it changes instead of counting lines; a match that is not unique is a question, not a write.
2. **One path, one read, one write.** The tool holds the per-path lock across the whole change, so no other call sees a half-applied edit.
3. **A read is the licence.** It refuses a path the conversation has not read, and a refusal takes that licence away, so the caller cannot write by guessing text.
4. **The receipt is the proof.** The answer says what moved below the change, so the caller learns the new coordinates without re-reading the file.
5. **The parser judges, never rewrites.** The text the caller quotes is the text that lands, and no reformat moves the line numbers the caller is about to use.

## 2. Deliberate non-goals and known limits

1. It never edits by line number; a change that cannot name one unique run belongs to `splice`, its exact-text counterpart.
2. It keeps the file's own line ending, so a change never churns lines it did not touch.
3. It takes one call, never a batch: a single quoted change is large enough that batching would only move the same bytes into one argument.
