# contract — the zone boundary

The shared vocabulary the app and the major zones use to talk, and nothing more.

## 1. Responsibility

This region defines the words the app and the major zones share: what a frame is and how it is posted and collected, what a zone declares it hears and claims, what it asks the screen to do, and what it leaves for the next zone. It carries values and definitions only — it never reaches the server, holds no configuration, and reads no settings.

## 2. Design intent

1. **Declaration is the interface.** A zone states the frames it hears and the inputs it claims; the app never inspects a payload.
2. **The zone knows the door.** A letter is written by the party that wants it, so no lookup between a zone and the wire must be kept in step.
3. **Two levels, no skipping.** The app talks to major zones; a major zone talks to its own sub-zones.
4. **The memo is part of the boundary.** It is owned by the app and handed only to the zone being started; nothing else can reach it.
5. **One color, one process.** The palette is a handle every zone holds, and a local ask changes only what the screen shows — it never reaches the server.

## 3. Known limits

1. Two major zones may claim the same input and nothing rejects it at boot; only the zone holding the screen receives an action, and only when it declared that claim.
2. A push whose kind the showing zone did not declare reaches nobody and raises no error, while a reply always goes to the zone that wrote the letter, whatever that zone declared.
