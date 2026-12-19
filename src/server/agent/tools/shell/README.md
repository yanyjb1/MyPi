# shell

Owns the command-line tools: turning raw command text into a safe, spawnable line and running it in the session's shell. It does not own the shell binary, the process group, the stop action, or any storage.

## 1. Responsibility boundary

1. Turns raw text into a spawnable command line and runs it, streaming output as it arrives.
2. Judges every command for destructive shapes before it can start, refusing or warning according to severity.
3. Stores and expands user-defined aliases; a name fixed by configuration stays read-only to the session.
4. Owns neither the shell program, the argument shape, nor how bytes are encoded: those belong to the platform.

## 2. Design intent

1. One gate for every command: aliases and stored-text references resolve first, so the judge sees the text that actually runs and no path around it exists.
2. A guard, not a sandbox: the model runs real commands; the classifier blocks machine-destroying shapes, warns on risky ones, and can hand a warning to the session for approval, without ever confining the process.
3. One backend, one shape: the platform owns the program, its argument form and its encoding; the tool owns only the text it speaks.
4. Rules as data over one normalized view: a dialect's shapes live in a compiled-in table and every rule is asked against a single fixed-column reading of a command, so a new shape is a review of words rather than of code and only a genuinely new kind of check touches the driver.
5. UTF-8 everywhere: every backend emits UTF-8, and a program that writes legacy bytes reads as garbled rather than being refused.

## 3. Deliberately not done / known limits

1. A backend that reports itself unguarded runs the line as written, so the classifier never sees it.
2. A locale forced in the environment can override the UTF-8 one the backend sets.
3. Aliases expand one head word per segment; they add no variables, functions or multi-line bodies.
4. A command's stdin is the null device, so a prompt reads end-of-input instead of the terminal.
