# figures — architecture

One zone among the app's zones, drawing inside the shared page frame. This note records what it may reach and how its parts hand work to one another.

## 1. Dependency boundaries

1. The whole page, with its heavy image dependencies, exists only under an optional compile-time feature; with it off nothing compiles it, registers it, binds its key or offers its command.
2. It may reach the shared page frame (its panel, hints and row budget), the zone contract (the trait it implements, its claims, outcomes, the size it is handed and the identifiers it returns), the terminal's own picture surface, the theme's colours and the language table.
3. It may reach the platform's path expansion and http client, plus the image-decoding and terminal-graphics libraries.
4. It never reaches another zone, the transcript renderer, the session lifecycle, the database or the agent loop; it meets the session only through the block frames it asks for and reads assistant text alone from them.
5. Painting is confined to the cells its own frame granted, inside the same draw; nothing outside paints its pictures.

## 2. Inside: the concept roles

1. Collection turns one assistant block's text into an ordered list of pictures, each a caption and an address, and marks whether an address is on this machine or on the web.
2. Fetching reads and decodes a picture on a thread of its own and keeps the recent results; it reports each address as ready, loading or failed, and starts only on the first want.
3. Painting fits one decoded picture inside the cells the frame granted, centres it, and draws it through the terminal's graphics protocol or a plain character fallback.
4. The page holds the conversation's picture list, the one on show, the granted size and the language; it asks the session for blocks, drives the fetch, and composes the words the frame places.

Work flows one way: text is collected into pictures; the shown picture drives a fetch when it is not yet held; a decoded picture drives a repaint the frame draws. Control returns to the page between frames, so a picture that lands wakes the loop to draw again.
