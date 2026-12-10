# search — architecture

## Dependency boundaries

1. The entry consumes only the tool contract, the environment it is handed, and the browser domain when the build carries it; it opens no storage of its own.
2. The open image side reaches `platform::http` for one GET per query and nothing else, so a picture source never needs a browser to exist.
3. The browser domain may be referenced only under its feature, for the text search and for the one image source that reads browser cards; a build without it offers neither and must not mention them in what it publishes.
4. Nothing here is reached directly: the registry and the tool table call the entry, and no other module reads an image source or the provider set.

## Internal roles

1. **The entry** owns the parameter table, the accepted provider set, the schema prose and the text/image branch; it holds no source of its own.
2. **The image side** holds the open sources and the browser one behind one trait, so every source answers the same question — one query, one batch of hits — and the entry never learns how a source names itself.
3. **A source** declares its own name and reads its provider's index; it never describes itself in prose, because the schema's description is the entry's and the build's.
4. **The shared image pieces** convert a provider's record into one hit, drop what is too small, clean the caption, and render the answer, so every source shares one notion of a usable picture and one shape of output.
5. **The context** carries the session's stop signal into every source, because a blocked HTTP read must end when the turn does rather than be polled.

## Must stay in step

1. The accepted provider set and what every build publishes: the open names plus the browser contribution, laid end to end, so no source is offered that no build compiles and none compiled is unreachable.
2. The image side's own name list, its source table and its dispatch: a source is reachable only when both name it.
3. The `IMAGE:` prefix and the branch: the prefix in a chosen name is what turns a query onto the image path, so a source's own name must carry it.
4. The provider description and the accepted set: every offered source is described once with its own phrase, and no name is described that is not offered.
5. `pages` and the browser's page walk: the tool passes the count and the domain decides when a page adds nothing new.