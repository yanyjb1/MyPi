# api — architecture

## 1. Dependency boundaries

1. Above it sits only the wire, which opens the api, hands it frames, and reports a connection joining or leaving; nothing above sees past these doors.
2. Below it sit the loop, storage and config: the loop books and drives a session's running turn, storage lends a reader and takes every write, and config supplies values the api never parses.
3. It must never know the front end, the terminal, SQL, column names or block bodies, and it opens neither a database connection nor a file of its own.
4. It carries the loop's events and storage's rows through untouched, renaming a stored shape only where a write's own vocabulary demands it.

## 2. Internal roles

1. The connection table registers each front end by its viewer id, refuses a frame before hello, and releases a slot on goodbye or a lost connection; the router then picks one read, write or subscription from a frame's kind and name and reads that name's arguments out of its payload.
2. The read side borrows a reader from storage and answers without touching a row's meaning, while the write side passes each write to storage, the loop or config and then emits a signal.
3. The approvals hub turns a tool's blocking approval request into a frame for the session's watchers and holds the session, project and global allowlists that answer it.
4. The subscribe side watches a session, opens turns, keeps the one pending mailbox letter, and closes a deleted session's stream.
5. The relay holds each session's viewers, its running turn and a buffer of what the turn has said, fans every frame to the watchers, and owns the writer slot that names whoever opened the turn.

## 3. Flow

1. A frame enters the connection table, the router sends it to the read, write or subscribe role, and that role either answers the connection or asks the relay to emit.
2. The relay's emitter and the loop's settled ranges share one queue per session, so a front end hears a turn's receipt before the next turn's first frame.
3. A connection that starts watching mid-turn is handed the buffer, so the frames the turn already produced reach it too.
4. A tool's approval request leaves through the approvals hub, is fanned over the relay to the session's watchers, and the watcher's answer releases the tool or records a standing allow.
