# web — design

The web as one language: pages, stylesheets and scripts, read and edited together.

## 1. Tool selection

1. Syntax checker → biome
2. Semantic checker → biome lint
3. Test support → none

## 2. Design intent

1. Five suffixes, one language: a DOM anchor is the seam where editing goes wrong, and three languages could not answer a renamed id in one query because a relation index only sees its own files.
2. The page is the hub: the graph follows what a page pulls in, and the relation index reads all three kinds together, so a stylesheet or a script is never read alone.
3. A missing target is said, not raised: a link to a file that is not there is a fact about the page shown in the module view, while the checker stays a report on the files a batch just wrote.
4. The parser is not tuned: it answers whether a text parses by biome's defaults, so neither indentation nor line width is negotiated per repository.
5. The parser asks and the commit obeys: every kind is asked with its formatter on so the gate judges, while a commit writes what the repository already decided its files read like.

## 3. Known limits

1. The upward walk reads whole directories and never the files beside the one viewed, so a same-directory import is not seen as an importer.
2. A style or script block is one piece of its page, never a file of its own.
3. A selector anchored only by an attribute is not matched, and a path built at run time is not followed.
4. biome must be on PATH; a repository that keeps it in a local package tree is not found.
