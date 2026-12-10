# reserved — architecture

## Dependencies

- Allowed: the zone contract types, the shared action and accent types, the desk hand types shared with the input zone, and the completion candidate model.
- Forbidden: it must not know the history zone, the session, the editor's text (it is fed), the socket, the database, the agent loop, the picker, or the tree; git is not scanned here.

## Internal roles

- The desk host owns the single seat, the frozen report, the frame decoding and the lifecycle: a hire closes the outgoing hand, records the new one, asks its pools and feeds it the workspace; settle drops a hand that will not stay and takes a fresh hand's report once it is ready.
- The hand contract fixes the rows a hand needs and the keys it borrows from arrival to departure, with optional hooks for arrival, readiness, staying, events, placement, text, keys, drawing and departure; a hand returns a replacement reply that the desk stores for the editor.
- The pools hold the model, profile and skill names decoded from one answer, shared by the completion hand.
- Each hand owns its own intake of raw answers, its own table or face, and the keys it reads: completion lists candidates, usage renders one bill per model plus the subagents' section, memo keeps names and versions across a list, history and read face.
- A shared renderer turns a placed block and its grid rows into drawn lines, and no block is ever wider than the strip.

## Control flow

- A height request asks the frozen report for its rows, clamped to the strip ceiling, or one idle row when nothing is frozen; assign records the granted rows and a borrowed-keys query returns the report's keys.
- The desk hears the workspace from the bus and hands it to the hand on duty; the parent carries a reply and any local effect up on its own path.
- Every hand draws its own rows in render; the desk only pads or cuts what comes back.
