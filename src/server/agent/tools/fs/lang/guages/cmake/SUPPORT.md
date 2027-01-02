# Dependencies

- syntax checker -> built-in zero-dependency CMake parser (in process, no external binary)
- formatter -> none
- semantic checker -> none
- test support -> none
- minimum supported version -> CMake 3.x

# Excluded support

1. Command-specific argument and signature validation
   - depends on target CMake version, loaded modules, and project policies.
2. Dynamic macro expansion altering control-flow block structure
   - cannot be resolved without evaluating CMake script runtime state.
3. Generator expression semantic validation (`$<...>`)
   - evaluated only at CMake generate time against the full build graph.
