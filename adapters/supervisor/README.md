# adapters/supervisor

A command-line bot that drives bridge sessions from a terminal script instead of an interactive screen. It is a client of the bridge door, never of the server, and it owns no session of its own; every round it starts belongs to the door.

## Responsibility

1. Keep a session booked on the bridge so its prefix cache survives between runs, and let it go again on request.
2. Send one prompt to a session, wait for that round to finish, and print the newest assistant reply.
3. Report a session's context usage and cost, and ask the door to compact a session whose context has grown.
4. Create a session with an optional first prompt, and interrupt a round that is running.
5. Answer in machine-readable form on request, so a script can drive it without parsing prose.

## Design intent

1. Booking before asking is what makes a cheap second round: the door keeps the session alive, and the supervisor only polls until the round ends.
2. A round is reported by the door, not guessed: the poll asks whether the round still runs, so an answer that never arrives is a timeout rather than a wrong reply.
3. A timeout is not a failure, so it reports itself as its own outcome and leaves the session booked; running again continues the same wait.
4. It depends only on the Python standard library, and everything it sends is a value the door already documents.

## Known limits

1. It shows one session at a time: no fan-out, no queue, no scheduling.
2. A reply is printed as text, so a round whose answer is a file path needs a second step to read it.
3. It never changes a live session's model, effort or profile; those are chosen when the session is created.