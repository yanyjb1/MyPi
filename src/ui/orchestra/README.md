# orchestra

## Responsibility boundary

A front end that conducts multi-role, round-based experiments from a declarative spec: it expands the parameter matrix into independent branches and drives each branch's round loop through a required external judge over a fixed built-in RPC surface, owning only mechanical execution and persistence. It owns no domain social rules and never interprets turn semantics or forwards speech between roles.

## Design intent

1. Roles are stateless between turns: a role's backend conversation is opened for its turn and dropped, sharing one global concurrency budget across all branches.
2. The engine owns only the round counter, session lifecycle, built-in functions, probes, and persistence; every social rule and phase transition lives in the external judge.
3. Failures never taint context or waste work: a failed turn rewinds to before its user message, tags the abandoned branch, and retries from the clean line while preserving prefix cache; exhausted retries or judge errors pause to a resumable checkpoint that reruns no completed inference or probe.
4. A probe forks and never taints: whether scheduled or judge-invoked, it asks on the live conversation and immediately rewinds, keeping the fork as a stored branch while the clean line continues.
5. Directory resolution and overwrite protection precede any backend resource: a fresh run that finds prior output asks for confirmation before wiping, and a resume must target an existing directory.

## Deliberate limits

1. Only a fixed built-in RPC surface is allowed; probing is a judge-invokable primitive, not a spec extension point.
2. Human-takeover roles are supported only in single-branch experiments launched with the browser observer, a condition enforced at startup.
