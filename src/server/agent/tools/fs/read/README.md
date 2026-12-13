# read

The tool answers one item per path: a file as a windowed slice of its lines, a directory as its own entries with every directory among them opened one level further, or one of a file's pieces whole and numbered. A file, or a piece, may carry the neighbourhood that points at it — the whole file's, or only the parts a fragment shows. It bounds its own answer, so the front door never has to measure a whole file. It does not search, edit, or write.

## 1. Design intent

1. Effective output over complete output: an answer carries only what a change needs — the block edges an edit can name, the neighbours a module is edited against, the documents a level already vouches for; and a fragment shows only the neighbours that name the parts it showed.
2. One shape for every answer: a header names the path, a body shows what was read, and a footer states what was left out, so a truncated answer is never mistaken for a whole one.
3. The entry file is the hinge: a module's neighbourhood is found from the source tree outward, never by asking a compiler.
4. A directory answer runs two levels deep: the first level says what is here, the second says where a module's files are.
5. A stamp appears only where a judgment is needed: a level whose documents are newer than the code beside it is vouched for instead of printing timestamps.

## 2. Deliberately not done / known limits

1. Upward import tracing does not follow glob re-exports, `include!`, `#[path]`, or `cfg`.
2. A module directory with no entry file is read by file names alone, and the answer says so.
3. An image is answered as a part only when the session can see; otherwise, and past its byte cap, it answers an error instead of text.
4. A file past the streaming cap is refused outright rather than streamed, since one line of it could still fill memory.
