# External binaries

- syntax checker -> sqruff
- formatter -> sqruff
- semantic checker -> sqruff lint
- test support -> none

# Excluded support

1. A missing sqruff
   - no verdict: without it every script passes both parse and format untouched.
2. A refusal sqruff states outside its JSON
   - only a parse break reported in its JSON stops a write; any other refusal is read as a document that parses.
3. Neither a dialect header nor a project configuration
   - one dialect is assumed, so another dialect's syntax may be judged by the wrong grammar.
