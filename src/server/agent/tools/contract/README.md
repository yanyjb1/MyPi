# contract

The shared contract between the tool layer and the loop: the shape of a batch, the environment a tool is handed, the result it returns, the job vocabulary, and the ports the loop answers.

## 1. Responsibility

1. This region defines the vocabulary both sides write in: how a batch of calls comes in, what a tool reads from its environment, what a call returns, and what a job looks like.
2. It owns no execution of its own: it runs nothing, holds no session, and never opens the database, the configuration file or the loop's state.

## 2. Design intent

1. One place, one meaning: a shared type, port or side effect lives here so the tool layer and the loop cannot disagree or drift into two copies.
2. Ports, not handles: every read the tool layer must not own arrives as a trait the loop implements, so no tool ever holds a database handle.
3. Effects travel with the result that caused them: a memo, an alias or a sub-session cannot exist apart from the call's output.
4. The environment is built once and lives as long as its session; a tool that reaches for an absent port fails there rather than guessing.

## 3. Deliberately not done

1. No behaviour beyond values and ports: a decision, a policy or an execution belongs to the loop or to a tool, never to the contract.
2. No concrete backend: it names what may be read or written, never how, so the loop stays free to answer differently.
