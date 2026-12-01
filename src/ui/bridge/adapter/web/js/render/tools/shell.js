// shell: the command as it was sent, colored, and the output it printed.

import { block as paintBlock } from "../highlight.js";
import { memo as readMemo, plain as spansOf } from "../spans.js";
import { pre } from "../tools.js";

export const label = () => "Shell";

// The command line, for a call whose model wrote no intent.
export function note(c) {
  return String(c.args.command || "");
}

// The command as it was sent, a `$` on its first line and the memo's colors on every line.
export function head(c) {
  const command = String(c.args.command || "");
  if (!command.trim()) return null;
  const node = pre("$ " + command);
  const spans = shift(spansOf(readMemo(c.memo)), "$ ".length);
  if (spans.size) paintBlock(node, spans, 1);
  return node;
}

// The output the call printed, whole.
export function tail(c) {
  return c.result.trim() ? pre(c.result) : null;
}

// The memo numbers the command's own lines, and the prompt stands in front of the first of them.
function shift(spans, by) {
  const out = new Map();
  for (const [line, edges] of spans) {
    out.set(line, line === 1 ? edges.map(([from, to, ink]) => [from + by, to + by, ink]) : edges);
  }
  return out;
}
