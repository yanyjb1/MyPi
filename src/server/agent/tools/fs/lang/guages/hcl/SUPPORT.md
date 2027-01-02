# External Tooling

Syntax gate -> Built-in pure-Rust parser (zero external binary, zero extra crate)
Formatter -> None
Semantic checker -> None
Test runner -> None
Minimum supported version -> HCL2 (Terraform 0.12+)

# Excluded Support

1. HCL1 legacy syntax (Terraform 0.11 and earlier)
   - Obsolete syntax superseded by HCL2.
2. Provider schema validation, resource reference checks, and expression type checking
   - Requires `terraform` / `tofu` binary and downloaded provider plugins.
3. Complex multi-line template directives (`%{ for ... }`) inside heredoc bodies
   - Too rare and context-dependent for lightweight static scanning.
