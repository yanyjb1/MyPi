# browser

A self-contained domain that drives a real browser to read pages, run searches and act on a page for the tool layer; it owns the browser's whole lifetime, the tabs it uses, and the text a model gets back, and it is not part of the tool layer itself.
It knows nothing about the api doors, storage or the front end, and the only thing it takes from outside is a launch setup handed in as a value, so this domain never reads a configuration file of its own.

## Design intent & principles

1. **A domain, not a tool.** The browser's behaviour is its own — when to start, how many tabs, when to reclaim them and when to die — while the tool layer only maps a call onto an operation.
2. **Always headed.** A verification challenge needs a window in front of a person, and a headed browser carries fewer automation tells than any headless mode, so there is no headless path to fall back on.
3. **One browser per process, started lazily.** Nothing launches until the first real operation; one persistent profile keeps logins, one window keeps the user able to supervise, and one handle gives the exit a single door.
4. **The kernel is asked, not guessed.** Two browser protocols run from the same launcher and the port itself answers which one it speaks, so no config key or file name can disagree with the binary.
5. **A real pointer.** A page script that calls a click method leaves a fingerprint no site has to trust; this domain injects presses the way a hand's would, so a page cannot tell a virtual press from a real one.

## Deliberate limits

1. A machine without a display cannot use this domain at all, because there is no headless fallback.
2. The parsers and providers are tuned against captured live pages rather than guaranteed to fit every layout.
3. A verification challenge is not solved: the domain waits for a human and never diagnoses the gate itself.
4. A control whose widget ignores the keyboard cannot be chosen, since the browser performs the choice rather than a script.
5. macOS has no parent-death equivalent, so only the explicit exit path covers it there.
