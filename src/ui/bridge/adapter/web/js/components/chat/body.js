// A message body in the three shapes the transcript reads it: the reader's own box, a prose body, a folded thought.
// Every one of them is markdown; only the frame around it differs.

import { build, text } from "../../core/template.js";
import { body } from "../../render/markdown.js";

// The reader's own line: the words as markdown, and the context a wrapper put before or behind them.
export function youBox(block) {
  const node = build("tpl-you");
  text(node, "prefix", block.prefix);
  text(node, "suffix", block.suffix);
  node.querySelector('[data-ref="body"]').innerHTML = body(block.content || block.text || "");
  return node;
}

// A prose body: the markdown itself, wherever it stands.
export function proseBox(source) {
  const node = build("tpl-prose");
  node.innerHTML = body(source || "");
  return node;
}

// A thought, folded to one line until it is opened.
export function thinkBox(source) {
  const node = build("tpl-think");
  node.querySelector('[data-ref="body"]').innerHTML = body(source || "");
  return node;
}
