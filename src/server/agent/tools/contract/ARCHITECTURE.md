# contract — architecture

## Dependency boundaries

1. The tool layer meets the loop only through this contract: a batch in, one result per call out, and the ports it answers; nothing else crosses here.
2. It may name the request half's call, message and event vocabulary, because a call and its result are written in it; it may not reach that half's stream, transport or decode.
3. It never touches the loop's session state, its row writers or the front end: what the tool layer must record it describes as a value, and what it must read arrives as a port.
4. Every port is filled by the loop in one place; the contract declares it and never assumes an implementation.
5. The environment is the one handle a tool receives; it carries the state a call may use and no route to anything the layer must not own.

## Internal roles

1. The entry contract is the loop's way in: the working-directory handle every call shares and the single entry that turns a batch of calls into one result each.
2. The environment is a session's conditions for its whole life, built once when the session is booked: its budget, its shell, its folders, its write ledger and the ports it holds.
3. The output is what one call hands back: its text, its memo, the effects the loop turns into rows, and where its full text went; a call cut short states the shared halt sentence here.
4. The job vocabulary is what a tool shares with the loop about background work: the task, when it is due, and what came back.
5. The ports are the loop's side of the contract: memos, history, jobs, children and exports the loop implements and a tool only reads.
