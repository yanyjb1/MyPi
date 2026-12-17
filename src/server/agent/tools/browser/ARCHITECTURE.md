# browser — architecture

## Dependency boundary

1. Reached only through the tools' one door; this entry is the only path into the browser domain and opens nothing itself.
2. Allowed inward: the environment it is handed — the session, the launch defaults and the site rules — and the browser domain.
3. Allowed outward: the language support that stamps an `eval` script's coordinates, which ride the result's memo.
4. Forbidden: it touches no api door, no storage, no configuration file and no front end; every browser fact stays in the domain.

## Internal roles

1. The entry owns the operation list, the three-field parameter table and the argument translation that fills only the fields an operation reads.
2. The domain owns the browser, the tab pool, the operations and the output; this entry hands it a call and takes back one rendered answer.
3. The memo is built here only for an `eval` call, painting the script text by its JavaScript; every other operation answers none.

## Must stay in step

1. The operation list and the domain's own operation names are one set under two names, so a new operation starts on both sides at once.
2. The three positional fields and the domain's richer input are one set under two shapes, since this entry is the only place the model learns their names.
