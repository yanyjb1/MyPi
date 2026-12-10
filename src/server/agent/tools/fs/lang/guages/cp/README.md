# cp

C and C++ as one language — C the half without types and namespaces, C++ the half with them — so a header never has to say which half wrote it.

## 1. Tool selection

1. Syntax checker → clang
2. Semantic checker → clang-check
3. Test support → none

## 2. Design intent

1. One domain, two halves: merging them removes the header question, because a header may be included by a C and a C++ file at once and a language owning one half would have to guess.
2. The build database decides what can be known: include directories, the graph's reach and the checker's flags all come from the build the project already describes.
3. No judge, no judgement: a missing toolchain reads as no verdict and lets the text through, and a missing database reports that nothing was checked rather than refusing the write.
4. A unit is a file: the compiler's own translation units are the only grouping, and they live in the build database, not the source.

## 3. Known limits

1. A macro that expands to a declaration is not seen; only the text is read.
2. An include found only through a system path, a generated header or a missing build directory lands nowhere.
3. A header the parser was never given ends its reading on the spot, so a syntax error below it goes unreported to the parser; the checker is the second opinion.
4. clang-format is the commit's formatter alone, since it reflows text without a syntax tree and cannot judge a text.
