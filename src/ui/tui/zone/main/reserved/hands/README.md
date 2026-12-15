# hands — the temporary panels that sit at the desk

## Responsibility boundary

This area holds the concrete hands that can occupy the reserved strip, one folder per hand, plus the drawing toolkit they share. It owns how each hand keeps its own view, decodes its raw answers and draws its own rows; it does not decide which hand is hired, when it leaves, how many rows it gets, or how the strip is laid out.

## Design intent

1. One folder per hand: a trigger panel lives entirely inside its own folder, so a hand can be added or removed without disturbing the others.
2. Shared drawing: every hand draws through one toolkit, so alignment and width limits are enforced in one place rather than re-implemented per hand.
3. Self-contained state: a hand reads only the answers it is fed and keeps its own view, so no hand depends on another's state or on a global.
4. A thin desk: a hand does its own work and returns finished rows, so the desk never learns a hand's subject matter.

## Deliberately not done / known limits

1. No cross-hand state: at most one hand is ever seated, so hands never coordinate or observe each other.
2. No self-service data: a hand never fetches the workspace or session itself; whatever it needs is handed to it.
3. A hand clamps its content to the strip it is given rather than asking for more rows than the desk allows.
