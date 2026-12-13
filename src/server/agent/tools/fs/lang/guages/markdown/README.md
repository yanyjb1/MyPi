# markdown

A note is a unit, and the notes it names are what hangs under it.

## 1. Tool selection

1. Syntax checker → none
2. Semantic checker → none
3. Test support → none

## 2. Design intent

1. A note names a note, not a path: the bare name is what an author writes and remembers, so a shared stem answers with every candidate rather than a silent first pick; a reference that carries a heading points at that part, so only references naming a shown part count when a fragment is read.
2. Links are a graph, not a check: a broken link shows as missing and never faults a write, because a note is written before the note it points at exists.
3. A file named in a code span is a pointer, but only a suffix this build knows makes it one.
4. Reading a table of contents reads the whole shelf: down prints each named note's length and headings, so one read shows what an index gathers.
5. No formatter, no checker, no tests: prose has no layout a tool should impose, and the structure is already the answer.

## 3. Known limits

1. Front matter's tags and aliases are read as lines, not as names this language exposes.
