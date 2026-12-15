# search — architecture

## Dependency boundaries

1. The entry consumes only the tool contract, the environment it is handed, and the browser domain when the build carries it; it opens no storage of its own.
2. A tab-driven image source and the text engines may reach the browser domain only under its feature; a build without it offers neither and must not publish them.
3. Nothing here is reached directly: the registry and the tool table call the entry, and no other module reads a source or the provider set.

## Internal roles

1. The entry owns the parameter table, the accepted provider set, the schema prose and the text/image branch; it holds no source of its own.
2. The image side holds every picture source behind one trait and answers one query with one batch of hits, so the entry never learns how a source names itself.
3. The environment carries the session and its stop signal into the entry and on into the image side, so a blocked read ends when the turn does rather than being polled.

## Must stay in step

1. The accepted provider set and what every build publishes: the engines plus the open image names plus the browser contribution, laid end to end, so no source is offered that no build compiles and none compiled is unreachable.
2. The `IMAGE:` prefix and the branch: the prefix in a chosen name is what turns a query onto the image path, so a source's own name must carry it.
3. The provider description and the accepted set: every offered source is described once with its own phrase, and no name is described that is not offered.
4. `pages` and the browser's page walk: the tool passes the count and the domain decides when a page adds nothing new.
