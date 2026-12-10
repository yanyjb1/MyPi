# shell

Owns the command-line tools: turning raw command text into a safe, spawnable line and running it in the session's shell. It does not own the shell binary, the process group, the stop action, or any storage.

## 1. Responsibility boundary

1. Turns raw text into a spawnable command line and runs it, streaming output as it arrives.
2. Judges every command for destructive shapes before it can start, refusing or warning according to severity.
3. Stores and expands user-defined aliases; a config-fixed name is read-only to the session.
4. Owns neither the shell program, the argument shape, nor how bytes are encoded — those belong to the platform.
5. Reads nothing directly: everything it needs, including the workspace scope and the session's backend, arrives through the environment it is handed.

## 2. Design intent

1. One gate for every command — aliases and stored-text references resolve first, so the judge sees the text that actually runs and no path around it exists.
2. A guard, not a sandbox — the model runs real commands; the classifier blocks machine-destroying shapes and warns on risky ones, without pretending to confine the process.
3. One backend, one shape — the platform owns the program, its argument form and its encoding; the tool owns only the text it speaks.
4. UTF-8 everywhere — every backend emits UTF-8, and a program that writes legacy bytes reads as garbled rather than being refused.
5. A deadline is not a stop — a command that runs past its deadline reports a failure on its result, distinct from a user stop.

## 3. Deliberately not done / known limits

1. The guard covers the unix shells only; the windows backends run the line as written.
2. A forced `LC_ALL` in the environment can still override the UTF-8 locale the unix backend sets.
3. Aliases expand one head word per segment; they add no variables, functions or multi-line bodies.
4. A command's stdin is the null device, so a prompt reads end-of-input instead of the terminal.
