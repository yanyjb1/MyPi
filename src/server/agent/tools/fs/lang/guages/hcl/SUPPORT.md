# Dependencies

- syntax checker -> built-in zero-dependency HCL2 parser (in process, no external binary)
- formatter -> none
- semantic checker -> none
- test support -> none
- minimum supported version -> HCL2 (Terraform 0.12+)

# Excluded support

1. HCL1 legacy syntax (Terraform 0.11 and earlier)
   - obsolete syntax superseded by HCL2.
2. Provider schema validation, resource reference checks, and expression type checking
   - requires `terraform` / `tofu` binary and downloaded provider plugins.
3. Complex multi-line template directives (`%{ for ... }`) inside heredoc bodies
   - too rare and context-dependent for lightweight static scanning.
