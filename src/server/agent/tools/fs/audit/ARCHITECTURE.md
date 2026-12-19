# audit — architecture

## Dependency boundaries

1. The receipt module registers one shell per answered call; the batch engine calls settle once after all calls finish.
2. It asks the language registry which checker, test runner, and unit root own a written file; it names no language itself.
3. It delegates formatting-on-commit and git operations to the language registry and git module, and reads the session ledger to keep user changes out of commits.

## Internal roles

1. The fault settlement collects check and test results once per unit, caches parsed line tables per file across test discovery and seam rendering, and splices diagnostics back into tool results in reverse line order.
2. The commit planner checks the session ledger against git status and ignore rules before running layout formatting, refuses early on collisions, and commits only the verified paths.

## Flow

1. As each write call is answered, the receipt module registers its audit shell and diagnostic insertion slots.
2. When the batch ends, settle takes the registered shells, runs checks and targeted tests, and attaches every diagnostic once.
3. If the batch queued a commit message and no check failed, the commit planner validates the ledger, formats only clean commit candidates, and writes the commit.

## Must stay in step

1. Dirty and ignored filtering must finish before layout formatting runs, so a refused commit never leaves modified files behind.
2. Diagnostic insertions per call must apply in descending line order so earlier lines do not shift later insertion offsets.
