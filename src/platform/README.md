# platform

The only layer that asks the operating system anything, and it asks no other layer of ours; everyone else reaches the OS through it.

## Responsibilities

1. Owns the operating-system boundary: it may consult the standard library and the OS, and it never calls back into any other layer of this program.
2. Owns the process-wide primitives and their lifecycle — the single environment mouth, the fixed clock offset, the timestamp templates and stamp shape, the in-memory log ring, the process's entropy stream, the resolved shell, the process tree, the stop signal, the heap tuning, the hand-written HTTP client, plus pure text decoding with no OS dependency.
3. Does not decide configuration or own a configuration file: it receives plain values from the layer above and hands answers back.

## Design intent

1. **One mouth for our directories.** Home, data, config, downloads and scratch are answered here and nowhere else, so every caller sees the same answer; a socket path is the wire's own business, not a directory this layer owns.
2. **One offset per process.** Taken once at startup from configuration or the machine, so stamps written far apart cannot disagree, and a bad offset name only mislabels time instead of failing the run.
3. **A shell is a value.** The resolved shell carries every difference a command line has, so no caller has to ask which system it is on.
4. **A handle is not the tree.** Dropping a process handle ends nothing; a tree lives until its leader exits, another entry stops it, or the main process ends.
5. **A typo stays visible.** Unrecognized template text is copied through rather than silently dropped.

## Deliberate limits and known constraints

1. **No tests here.** Timing, the offset and the environment are exercised by running the program, not by unit tests.
2. **Windows is second-class in places.** The process, shell and clock carry both families, but the parent-death guarantee reaches only the tree leader on unix and macOS has none, so rare stray children can survive a following tree.
3. **The log never lands.** It is a bounded ring in memory, read while the process runs and gone at restart.
