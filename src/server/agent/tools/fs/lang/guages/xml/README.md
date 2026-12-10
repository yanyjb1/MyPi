# xml

An XML document: each element's start and end tags are its piece, and the parser judges the pairing.

## 1. Tool selection

1. Syntax checker → quick-xml
2. Semantic checker → none
3. Test support → none

## 2. Design intent

1. Pairing is the syntax a model breaks: the element tree is the structure, and a dropped or mismatched closing tag is what makes a document unreadable, so that is what the parser answers.
2. Attributes are not judged: a stricter judge for quoting rules would cost a second parser for a fault an edit almost never makes.
3. Two elements of one tag need names: the id or name an element carries tells repeated tags apart, so an anchor does not answer for every item in the file.

## 3. Known limits

1. An attribute's quoting and a document's single root are unchecked.
2. A tag and its end written on the same line as their content is one piece, so a nested element sharing that line cannot be named separately.
3. Namespaces are read as part of the tag's text rather than split off.
