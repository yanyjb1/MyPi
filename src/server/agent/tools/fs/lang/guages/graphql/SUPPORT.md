# External Tooling

Syntax gate -> Built-in pure-Rust parser (zero external binary, zero extra crate)
Formatter -> None
Semantic checker -> None
Test runner -> None
Minimum supported version -> GraphQL June 2018 / October 2021 spec

# Excluded Support

1. Schema-to-operation type checking and fragment cycle detection
   - Requires a full GraphQL schema compiler and cross-file document graph.
2. Embedded GraphQL inside JS/TS tagged template literals (`gql`...``)
   - Mixed-language embedding belongs to host language tooling rather than standalone `.graphql`/`.gql` files.
3. Executable shorthand anonymous queries without `query` keyword in outline
   - Ambiguous at top level without full AST parsing; still accepted by the syntax gate.
