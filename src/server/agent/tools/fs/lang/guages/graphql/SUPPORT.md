# Dependencies

- syntax checker -> built-in zero-dependency GraphQL parser (in process, no external binary)
- formatter -> none
- semantic checker -> none
- test support -> none
- minimum supported version -> GraphQL June 2018 / October 2021 spec

# Excluded support

1. Schema-to-operation type checking and fragment cycle detection
   - requires a full GraphQL schema compiler and cross-file document graph.
2. Embedded GraphQL inside JS/TS tagged template literals
   - mixed-language embedding belongs to host language tooling rather than standalone `.graphql`/`.gql` files.
3. Executable shorthand anonymous queries without `query` keyword in outline
   - ambiguous at top level without full AST parsing; still accepted by the syntax gate.
