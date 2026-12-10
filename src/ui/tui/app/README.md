# app

The front end's centre: it keeps the one session handle, orders the zones, decides who shows, and carries every letter between the zones and the session across one post box. It does not paint the terminal, touch the wire, or know any zone's internals.

## 1. Design intent

1. **One handle.** The session lives here and nowhere else below it, so no zone can open a second connection or hold a copy that drifts.
2. **One box.** A zone never names a door to the app; it writes the letter itself, and the app only moves it.
3. **The poster is known.** The box stamps every letter, so a reply needs no number and no second table.
4. **Declaration, not inspection.** A zone hears only what it declared it hears, and receives an input only if it claimed that input.
5. **The memo is a transaction, and the draft is one too.** The memo lives between one handover and the next and is cleared by attaching or detaching; what a session opens with is one shared structure, written by whoever the user asked and read when the row is created.

## 2. Deliberately not done

1. No inspection of a zone's internal state: routing follows only the kinds and claims a zone declared.
2. No interpretation of the wire or a door's payload: the app moves letters, and reads only the row its own draft request creates.