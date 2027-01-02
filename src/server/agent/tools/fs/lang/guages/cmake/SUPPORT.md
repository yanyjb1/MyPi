# External Tooling

Syntax gate -> Built-in pure-Rust parser (zero external binary, zero extra crate)
Formatter -> None
Semantic checker -> None
Test runner -> None
Minimum supported version -> CMake 3.x

# Excluded Support

1. Command-specific argument and signature validation
   - Depends on target CMake version, loaded modules, and project policies.
2. Dynamic macro expansion altering control-flow block structure
   - Cannot be resolved without evaluating CMake script runtime state.
3. Generator expression semantic validation (`$<...>`)
   - Evaluated only at CMake generate time against the full build graph.
