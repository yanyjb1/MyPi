# memo — architecture

## Internal roles

1. **The note** is one named body under a scope; a write is an effect the loop lands, a read a structured answer, and the body carries the coordinates of its own lines so a reader can paint it.
2. **The checklist** is a single list replaced whole; a tick refers to the positions a view printed, and the list is the fold of recorded calls from the newest reset.
3. **The history** queries what a session recorded and shows whole rows by block, lifting a long listing into a file while every row still rides the answer's structured side.

## Dependency boundaries

1. Storage is off-limits: no database, configuration or session row is opened; whatever must be recorded is described as an effect, and whatever must be read arrives through a port.
2. Reading recorded history goes through the loop's source; a listing past its cap is lifted into a file beside the still-complete answer.
3. A note's coordinates come from the language layer, so the tool never renders a body itself.
4. The family is reached through the engine and the registry like every other tool; it adds no enablement condition of its own.

## Must stay in step

1. A note's write effect and the loop's memo operation are one vocabulary; neither side may carry a second.
2. A note's body and the coordinates a card paints it with are built from the same text, so a body either leaves empty is drawn plain.
3. The checklist's replay and its operations agree: a new operation starts among the operations and is replayed there.
4. A history export's name and the export directory: the name carries the session and the parameters, so one session overwrites its own file and no two sessions collide.
