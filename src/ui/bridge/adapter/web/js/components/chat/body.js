// A message body in the three shapes the transcript reads it: the reader's own box, a prose body, a folded thought.
// Every one of them is markdown; only the frame around it differs, and the code inside it wears the block's colors.

import { build, text } from "../../core/template.js";
import { body, paintCodes } from "../../render/markdown.js";
import { mount as mountFigures } from "../../render/figures.js";
import { memo as readMemo, plain as spansOf } from "../../render/spans.js";
import { state } from "../../core/store.js";

// One block's fenced code painted by the block's own memo; a block with no memo stays plain.
function codes(root, block) {
  paintCodes(root, spansOf(readMemo(block && block.memo)));
  return root;
}

// The reader's own line: the words as markdown, and the context a wrapper put before or behind them.
export function youBox(block) {
  const node = build("tpl-you");
  text(node, "prefix", block.prefix);
  text(node, "suffix", block.suffix);
  node.querySelector('[data-ref="body"]').innerHTML = body(block.content || block.text || "");
  mountFigures(node);
  return node;
}

// A prose body: the markdown itself, wherever it stands.
export function proseBox(source, block) {
  const node = build("tpl-prose");
  node.innerHTML = body(source || "");
  const out = codes(node, block);
  mountFigures(out);
  return out;
}

// A thought, folded to one line until it is opened; its markdown is parsed the first time it opens, then kept.
const thoughts = new WeakMap();

// Build the thought's DOM from the source it was handed, once: called when it opens, never for a closed box.
function materialize(node) {
  const held = thoughts.get(node);
  if (!held || held.done) return;
  held.done = true;
  node.querySelector('[data-ref="body"]').innerHTML = body(held.source);
  codes(node, held.block);
  mountFigures(node);
}
export function thinkBox(source, block) {
  const node = build("tpl-think");
  thoughts.set(node, { source: source || "", block, done: false });
  // A closed thought holds its source and nothing else: opening it mounts the DOM next frame, so a click answers before the parse does.
  node.addEventListener("toggle", () => {
    if (node.open) requestAnimationFrame(() => materialize(node));
  });
  if (state.fold.think) materialize(node);
  return node;
}
