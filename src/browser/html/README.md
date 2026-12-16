# html

The page as text: a page's markup scanned against a site rule for the kept markup and the controls it offers, and that kept markup turned into the Markdown a model reads. This area owns both halves and is the only place in the program where Markdown is produced.

## 1. Design intent & principles

1. Cheap over faithful. Prose is read to be understood, not rendered back, so a line carries words rather than a layout, and nothing is padded or aligned to look like the page it came from.
2. The answer is prose, and controls are named beside it in their own list. The text a model reads therefore never carries interactive furniture, and the same page yields one prose answer and one control answer.
3. One filter for every page. Subtrees and class tokens that no page is ever read for are removed before any site rule is consulted, so prose and controls both come out free of chrome whatever the site.
4. A control is a stable address, not a position on the page: what a model is told is what it can hand back to the browser later.
5. CJK keeps its own gaps. A break between two CJK characters is layout rather than a word gap, so no space is invented there.

## 2. Deliberate limits

1. A cell spanning several columns occupies one place in a row, because a flat line has no grid to place it in.
2. A page whose prose an element's own style hides is still read, since no style sheet is consulted.
3. Prose fidelity is bounded by the platform's page-oriented parser: it repairs the closers real pages omit, not every closer a specification allows.
4. A control list too long to show inline is written to a file, so a model may have to open that file rather than see every control in the answer.