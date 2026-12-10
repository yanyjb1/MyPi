# json

A JSON document: its containers are pieces, and its own parser is the only judge of whether it reads.

## 1. Tool selection

1. Syntax checker → serde_json
2. Semantic checker → none
3. Test support → none

## 2. Design intent

1. The shape, not the content: a large document folds to its containers, so a model sees which key holds what and where it starts without drowning in entries.
2. One bundle, no dependency: its parser was already a direct dependency, so the format costs the build nothing.
3. No formatter: a rewrite would cost the comments and quoting the user wrote, so a commit leaves the file exactly as the model wrote it.
4. A comment is not JSON: the file is read strictly, and a comment is a refusal that names its line.

## 3. Known limits

1. A document written on one line is one piece, so no container inside it can be named.
2. A container's key is read from the text before its bracket, so two containers opened on one line number only the last by key.
3. `.jsonc` and `.json5` are not claimed, since both allow comments and trailing commas the parser refuses.
