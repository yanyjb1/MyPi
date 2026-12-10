# notebook

An IPython notebook is located, not modelled: each of its cells is one piece a tool can name.

## 1. Tool selection

1. Syntax checker → ruff
2. Semantic checker → ruff check
3. Test support → none

## 2. Design intent

1. A cell is where a model thinks: the answer to where something lives is a cell, not a line, so the piece boundaries are the braces a cell occupies.
2. The cell number is ruff's number: two tools name cells and both count from one, so a fault, a header and an answered span point at one cell.
3. Locating, not modelling: a notebook declares no imports a graph could follow and runs no module of its own, so it carries a place and not a unit.
4. A row is not a line: ruff counts rows of Python, so the scan counts each source string's own escapes and a fault lands on a line a reader can find.

## 3. Known limits

1. A notebook whose JSON is laid out on one line is one piece holding the whole file.
2. A raw cell whose bytes are not UTF-8 is reported against the notebook rather than the cell.
3. ruff must be on PATH; a project that keeps it in a virtual environment is not run.
