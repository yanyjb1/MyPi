# subagent

The `task` tool spawns child sessions from templates and returns at once; the `final` tool is how a child hands its work back. This region only describes children and lets them finish — it never runs a child session, writes session rows, or owns storage and streams.

## Design intent

1. A child is a full session, not a separate process: it reuses the loop, storage, and stream, and its tool list is corrected once at spawn so it can never spawn children of its own.
2. Templates plus variables: a template carries the child's tools and prose, so a call fills only the variables instead of restating the whole instruction.
3. One answer file, one submit: a child's work is unfinished until it submits, and a child that ends without a submit is nudged and then dropped.
4. The spawn call returns immediately; every independent slice belongs in the same call, and one item's failure never stops the ones after it.

## Deliberately not done

1. A child takes no user messages.
2. Only a template's `tools` front matter is read.
3. A child runs on a model from the parent's roster; an address outside it is refused.
4. The parent never names the finish tool, and a main session never resolves it.
