# tui

The terminal front end: it takes the terminal, turns raw input into actions, routes server frames to the one zone that shows, and paints that zone's rows. It knows nothing of the server process, the database, the socket, the agent loop, or the model.

## 1. Responsibilities and boundaries

1. Own the terminal: the alternate screen, the keyboard flags, the size, and one frame drawn at a time.
2. Turn input into actions and hand each action to the single zone that claimed it.
3. Classify server frames by kind, deliver them to the showing zone, and carry that zone's requests back out.
4. Own no conversation state beyond which session is attached: the session holds the conversation, each zone holds what it declared, and the only frame the front end reads is the reply to its own session-creation request.

## 2. Design intent

1. Declare, do not guess: a zone states which input and which frame kinds it hears, and the front end never looks inside a frame to decide.
2. Only the showing zone talks: the display right is the right to interact, so a zone that is not showing neither hears nor asks.
3. Local concerns are the floor: terminal and connection facts reach every zone without a declaration, because every zone must survive them.
4. The front end is a postman with a ledger: it classifies, stamps the session id, and lands requests without holding a conversation of its own.

## 3. Deliberate non-goals and known limits

1. Suspend and resume have no trigger path; raw mode turns the suspend key into an ordinary key.
2. A zone started again re-asks what it needs; there is no warm handover of data.
3. Animation is per zone and rare: a zone may name a period at which time alone rewrites its rows, and today only a running spinner uses it, so a tool card grows with its pieces but never repaints between them.
