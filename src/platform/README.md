# platform

The only layer that asks the operating system anything, and it asks no other layer of ours; everyone else reaches the OS, the clock, the network and the process world through it.

## 1. Responsibilities

1. Owns the operating-system boundary: it may consult the standard library and the OS, and it never calls back into any other layer of this program.
2. Owns the process-wide primitives and their lifetimes: the single environment mouth, the fixed clock offset, the stamp shape its templates render, the in-memory log ring, the process's entropy stream, the resolved shell, the process tree, the stop signal and the heap tuning.
3. Owns the pure services that touch no OS at all: character-reference decoding, query percent-encoding, and the tree a page's markup is parsed into.
4. Owns the process's one outbound HTTP client, so no other layer opens a connection of its own.
5. Does not decide configuration or own a configuration file: it receives plain values from the layer above and hands answers back.

## 2. Design intent

1. One mouth for our directories. Home, data, config, downloads and scratch are answered here and nowhere else, so every caller sees the same answer; a socket path is the wire's own business, not a directory this layer owns.
2. One offset per process, taken once at startup from configuration or the machine, so stamps written far apart cannot disagree; a bad offset name only mislabels time instead of failing the run.
3. A shell is a value. The resolved shell carries every difference a command line has, so no caller has to ask which system it is on or how a program is quoted.
4. A handle is not the tree. Dropping a process handle ends nothing; a tree lives until its leader exits, another entry stops it, or the main process ends.
5. A typo stays visible. Unrecognized template text is copied through rather than silently dropped, and a page's omitted closers are repaired rather than swallowing the markup under them.

## 3. Deliberate limits and known constraints

1. No tests here. Timing, the offset, the process tree and the environment are exercised by running the program, not by unit tests.
2. Windows is second-class in places. The process, shell and clock carry both families, but the parent-death guarantee reaches only the tree leader on unix, and macOS has none, so rare stray children can survive a following tree.
3. The log never lands. It is a bounded ring in memory, read while the process runs and gone at restart.
4. The HTML tree is page-oriented rather than spec-complete: it suits reading what real pages send, not validating markup.
5. A blocked socket read is cut by the stop signal rather than by polling, so a dead host can never outlive the turn that asked.