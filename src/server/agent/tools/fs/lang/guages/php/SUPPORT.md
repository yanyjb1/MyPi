# External binaries

- syntax checker -> `php -l` (stdin)
- formatter -> `mago fmt --stdin-input` (optional, skipped when `mago` is not on PATH)
- semantic checker -> `php -l <file>` + `phpstan` (optional, skipped when `phpstan` is not on PATH)
- test support -> none

# Excluded support

1. Legacy mixed HTML/PHP template files
   - Only modern PHP 8+ backend files (`<?php`, PSR-4 `namespace`/`use`, brace-delimited declarations) are modeled.
2. Dynamic `include`/`require` paths
   - Paths built with runtime variables stay visible as external edges.
