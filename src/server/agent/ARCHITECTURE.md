# agent — architecture

## Dependency boundaries

1. Dependency flows one way from the loop outward: the loop drives the request half and the tool table, and neither of the other two drives the other.
2. Only the loop reaches storage and configuration; the request half and the tool table receive every value they need in their inputs.
3. The request half writes blocks through a sink the loop hands in and never writes a turn row; the tool table reads and writes only through the environment the loop provides.

## Internal roles

1. The loop is the stateful part: it owns sessions, turns, the stored rows and the live line.
2. The request half turns one outbound call into a stream, cuts the reply into blocks and hands them to the loop's write end.
3. The tool table is called through the environment and returns finished calls and results; it holds no state across calls.

## Flow of control

1. A turn holds the loop; the loop asks the request half for one lap, runs the calls it receives through the tool table, then hands the finished results back to the request half as blocks.
2. Every block the request half lands becomes a stored row the loop owns; the pieces it streams reach the live line, and the loop alone decides what the session does next.
