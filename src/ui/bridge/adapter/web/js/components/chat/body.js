// A message body in the three shapes the transcript reads it: the reader's own box, a prose body, a folded thought.
// Every one of them is markdown; only the frame around it differs, and the code inside it wears the block's colors.

import { build } from "../../core/template.js";
import { body, paintCodes } from "../../render/markdown.js";
import { blockText } from "../../core/format.js";
import { mount as mountFigures } from "../../render/figures.js";
import { memo as readMemo, plain as spansOf } from "../../render/spans.js";
import { state } from "../../core/store.js";
import { hold } from "../../core/view.js";

// One block's fenced code painted by the block's own memo; a block with no memo stays plain.
function codes(root, block) {
  paintCodes(root, spansOf(readMemo(block && block.memo)));
  return root;
}

// Full prefix/suffix source kept per wrap element so hover/tap can show the unclipped text.
const wrapSource = new WeakMap();
let tipEl = null;
let tipAnchor = null;
let tipPinned = false;
let tipTimer = 0;

function ensureTip() {
  if (tipEl) return tipEl;
  tipEl = document.createElement("div");
  tipEl.className = "wrap-tip";
  tipEl.setAttribute("role", "tooltip");
  tipEl.hidden = true;
  tipEl.addEventListener("mouseenter", () => {
    clearTimeout(tipTimer);
  });
  tipEl.addEventListener("mouseleave", () => {
    if (!tipPinned) scheduleHide();
  });
  document.body.appendChild(tipEl);
  document.addEventListener("click", (e) => {
    if (!tipEl || tipEl.hidden) return;
    if (tipEl.contains(e.target) || (tipAnchor && tipAnchor.contains(e.target))) return;
    hideTip();
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") hideTip();
  });
  window.addEventListener("scroll", () => hideTip(), true);
  return tipEl;
}

function hideTip() {
  clearTimeout(tipTimer);
  if (tipAnchor) {
    delete tipAnchor.dataset.open;
    tipAnchor = null;
  }
  tipPinned = false;
  if (tipEl) tipEl.hidden = true;
}

function scheduleHide() {
  clearTimeout(tipTimer);
  tipTimer = setTimeout(hideTip, 140);
}

function canExpand(el) {
  const held = wrapSource.get(el);
  if (!held) return false;
  return held.hasMore || el.scrollWidth > el.clientWidth + 1;
}

function showTip(el, pin) {
  const held = wrapSource.get(el);
  if (!held || !canExpand(el)) return;
  clearTimeout(tipTimer);
  const tip = ensureTip();
  if (tipAnchor && tipAnchor !== el) delete tipAnchor.dataset.open;
  tipAnchor = el;
  tipPinned = pin;
  el.dataset.open = "1";
  tip.textContent = held.raw;
  tip.style.visibility = "hidden";
  tip.hidden = false;

  const rect = el.getBoundingClientRect();
  const tipRect = tip.getBoundingClientRect();
  const margin = 12;
  let left = Math.min(rect.left, window.innerWidth - tipRect.width - margin);
  left = Math.max(margin, left);
  let top = rect.top - tipRect.height - 6;
  if (top < margin) {
    top = rect.bottom + 6;
  }
  if (top + tipRect.height > window.innerHeight - margin) {
    top = Math.max(margin, window.innerHeight - tipRect.height - margin);
  }
  tip.style.left = `${left}px`;
  tip.style.top = `${top}px`;
  tip.style.visibility = "";
}

function mountWrap(root, ref, raw) {
  const el = root.querySelector(`[data-ref="${ref}"]`);
  if (!el) return;
  if (raw == null || String(raw).trim() === "") {
    el.hidden = true;
    el.textContent = "";
    return;
  }
  const full = String(raw);
  const lines = full
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  if (lines.length === 0) {
    el.hidden = true;
    el.textContent = "";
    return;
  }
  const hasMore = lines.length > 1;
  el.hidden = false;
  el.textContent = hasMore ? `${lines[0]} …` : lines[0];
  if (hasMore) {
    el.dataset.more = "1";
  } else {
    delete el.dataset.more;
  }
  wrapSource.set(el, { raw: full, hasMore });
  el.addEventListener("mouseenter", () => {
    if (!tipPinned) showTip(el, false);
  });
  el.addEventListener("mouseleave", () => {
    if (!tipPinned) scheduleHide();
  });
  el.addEventListener("click", (e) => {
    if (!canExpand(el)) return;
    e.stopPropagation();
    if (tipPinned && tipAnchor === el) {
      hideTip();
    } else {
      showTip(el, true);
    }
  });
}

// The reader's own line: the words as markdown, and the context a wrapper put before or behind them.
export function youBox(block) {
  const node = build("tpl-you");
  mountWrap(node, "prefix", block.prefix);
  mountWrap(node, "suffix", block.suffix);
  node.querySelector('[data-ref="body"]').innerHTML = body(blockText(block));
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
    if (node.open) hold(() => materialize(node));
  });
  node.open = state.fold.think;
  if (state.fold.think) materialize(node);
  return node;
}
