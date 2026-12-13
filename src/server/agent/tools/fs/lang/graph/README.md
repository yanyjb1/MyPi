# graph — design

The neighbourhood of a file, or of a piece of it, built from a language's facts and printed by that language or by a default: it answers for a text and the scope that text speaks for, not only for a whole file on disk.

## 1. Design intent

- One view for every language, so a new language supplies one set of facts and nothing here learns its name.
- No language knowledge here: only the registry says which suffixes a walk may read, and no module, entry or manifest is known to this layer.
- Facts speak files while the machine speaks units; that split keeps unit identity and inward/outward counting in one place.
- The machine never decides how to narrate: it offers the parts and a default arrangement, and a language that wants its own wording writes a view.
- The disk is read once per batch behind one door, so a second reader of a path neither reads nor parses it again.

## 2. Known limits

- A walk stops at a deadline and drops an overrunning level whole, so a deep tree may report fewer importers than exist.
- A scoped neighbourhood shows only the importers a language admits by part, so a fragment can report fewer importers than the whole file would.
- The view carries no budget: it is printed whole.
