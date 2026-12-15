# styles

This directory owns the web adapter's whole visual cascade: the ordered set of stylesheets that paints every region of the page. It owns no markup, no DOM structure and no behavior — the page supplies those, and the sheets only answer the class names and attributes it already carries.

## Design intent

1. Precedence is declared, not inherited from load order: one ordered ladder of cascade layers fixes which concern overrides which, so a sheet may arrive at any moment and still land where it belongs.
2. One palette is spoken through a single set of names, each light written out completely under those same names, so no sheet ever asks which theme is on.
3. The page's spatial frame is settled once and apart from the pieces that fill it, so frame and filling never fight over the same rule.
4. The reusable shapes stay region-agnostic while each region composes only its own specifics, so the shared base never calcifies around one screen.

## Deliberately not done

1. No per-region palettes and no inline colors: every color descends from the shared tokens, so a theme swaps in one move.
2. No behavior and no state of its own: the sheets reflect attributes the page already sets and never decide them.
