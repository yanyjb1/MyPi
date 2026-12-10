# tui — architecture

## 1. Dependency boundaries

1. It may reach the session for the shared connection and the structural window, the i18n layer for display text, the version control layer for statusline facts, the escape stripper that keeps control bytes out of a card, and the platform for one memory-reclaim call at the wide moments a round gives.
2. It is entered from the process entry point through a single run function.
3. It must not reach the server process, the database, the socket, the agent loop, or the model.

## 2. Inside

1. The frame loop owns the terminal and turns once per round; the app owns the session, the zone registry, the single display right, the handover memo, and the one outbound post box.
2. A zone declares the input claims and frame kinds it hears, answers input, frames, and ticks, and renders its own rows; the app only ever talks to the zone currently holding the screen.
3. Supporting roles sit beneath the app: the screen handles the alternate screen and the raw read, input projection turns terminal events into actions, text supplies width, truncation, wrapping, and the shared card frame, theming carries the live accent and the fixed and syntax palettes, display text localizes strings, and the wake queue gathers the events that turn the loop.
4. One round, in order: the size, then whatever woke the loop (an action, a focus change, a stop signal, or a server frame), then the showing zone's tick, a draw when its rows moved or an animation fell due, then a sleep until the next event or animation frame.
5. The app classifies a frame by kind and checks the showing zone's declaration before handing it over; it lands local asks itself and sends every outbound request through one path that stamps the session id.

## 3. Must stay in sync

1. The upstream frame kinds and the app's classification: one wire class maps to one declared kind.
2. Actions and claims: every new action kind has to fall under a claim.
3. The zone contract and every implementation evolve together.
4. Boot order holds the first screen: attach the session before the first zone is started.
5. A zone's mutations, its revision, and its animation period move together: a change that skips the bump never draws, and a time-driven row's period is also the loop's sleep budget.

## 4. Not wired

1. Suspend and resume: no trigger path, no handling.
2. The main zone's internal bus is the only cross-sub-zone channel; there is no other.
