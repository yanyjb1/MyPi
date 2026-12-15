# styles architecture

The roles the cascade is split into, and how a value and its precedence move between them; the design and its reasoning are in `README.md`.

## Dependency boundaries

1. The flow is one way: the page's markup and attributes call the sheets, and the sheets never read or drive behavior.
2. Precedence comes from the declared layer ladder, never from import order, so a sheet introduced later joins its declared layer instead of jumping the queue.
3. A regional sheet may lean on the shared primitives and the tokens; the shared primitives must never name a region.
4. No region reaches into a neighboring region; each composes only from the shared base.

## Internal flow

1. The sheets form an ordered ladder of layers: a bare reset baseline, then the named values, then the spatial frame, then the reusable shapes, then the region-bound pieces.
2. A value originates in the named tokens and descends outward; each later layer refines what the earlier ones establish, so a region overrides a primitive, a primitive overrides the frame, and the frame overrides the bare reset.
3. The theme is one state that swaps the whole palette through a single set of names, so no layer branches on which light is on.
