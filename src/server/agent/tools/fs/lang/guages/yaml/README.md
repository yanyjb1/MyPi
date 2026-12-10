# yaml

A YAML document: every key and every item is a piece, and the only question the parser asks is whether the text is legal YAML.

## 1. Tool selection

1. Syntax checker → serde_yaml
2. Semantic checker → none
3. Test support → none

## 2. Design intent

1. Legality, not dialect: a workflow, a compose file and a Kubernetes manifest are ordinary YAML, and what the parser refuses is what no YAML parser would accept.
2. A template is not YAML: a Helm directive standing on its own line is refused, which is the parser doing its job rather than a gap.
3. Indentation is the structure: a key's reach is decided by the lines indented deeper than it and nothing else.
4. Duplicates are errors: the parser refuses a key written twice in one mapping, the classic copy-paste accident.

## 3. Known limits

1. A flow collection written across several lines has its entries on lines no piece numbers.
