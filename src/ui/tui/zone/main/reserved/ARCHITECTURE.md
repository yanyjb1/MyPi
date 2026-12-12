# reserved — architecture

## Dependencies

1. Allowed: the zone contract types, the shared action and accent types, the desk hand types shared with the input zone, and the completion candidate model.
2. Forbidden: it must not know the history zone, the session, the editor's text (it is fed), the socket, the database, the agent loop, the picker, or the tree; git is not scanned here.

## Internal roles

1. The desk host owns the single seat, the frozen report and the lifecycle: a hire dismisses the outgoing hand, records the new one, asks its pools and feeds it the workspace, and settling drops a hand that will not stay and takes a fresh hand's report once it is ready.
2. The hand contract fixes the rows a hand needs and the keys it borrows from arrival to departure, lets it react to arrival, readiness, staying, input and departure, and returns a replacement reply the desk stores for the editor.
3. The pools hold the model, profile and skill names decoded from one answer, shared by the hands.
4. Each hand owns its own intake of raw answers, its own keys and its own drawing; the desk only places, pads and clamps what comes back.
5. A shared renderer turns a placed block and its grid rows into drawn lines, and no block is ever wider than the strip.

## Control flow

1. A height request asks the frozen report for its rows, clamped to the strip ceiling, or one idle row when nothing is frozen; assigning records the granted rows and a borrowed-keys query returns the report's keys.
2. The desk hears the workspace from the bus and hands it to the hand on duty, while the parent carries a reply and any local effect up on its own path.
3. Every hand draws its own rows in render; the desk only pads or cuts what comes back.
