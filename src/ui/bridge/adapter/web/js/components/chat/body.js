// Unified block body renderer for both settled history and live streaming: user box, prose, folded thought, tool card,
// and compaction summary. One builder per block kind, supporting both one-shot rendering and incremental streaming growth.

import { build, ref } from "../../core/template.js";
import { Text, body, paint, paintCodes } from "../../render/markdown.js";
import { blockText } from "../../core/format.js";
import { mount as mountFigures } from "../../render/figures.js";
import { memo as readMemo, plain as spansOf } from "../../render/spans.js";
import { restate, view as toolView } from "../../render/tools.js";
import { state } from "../../core/store.js";
import { hold } from "../../core/view.js";

function codes(root, block) {
  paintCodes(root, spansOf(readMemo(block && block.memo)));
  return root;
}

// Incremental markdown state for growing hosts (streaming prose, open streaming thoughts, streaming compaction summary).
const streamState = new WeakMap();

// Paint only the tail segments that grew since the last frame; figures are mounted only on newly created nodes.
function paintIncremental(host, parts, chunks) {
  const tail = parts.tailIndex();
  for (let i = chunks.length - 1; i >= tail; i -= 1) {
    for (const node of chunks[i]) node.remove();
    chunks.pop();
  }
  let hasPill = false;
  for (let i = chunks.length; i < parts.segs.length; i += 1) {
    const html = paint(parts.segs[i]);
    if (!hasPill && html.includes("cite-pill")) hasPill = true;
    const probe = document.createElement("div");
    probe.innerHTML = html;
    mountFigures(probe);
    const made = [...probe.childNodes];
    for (const node of made) host.append(node);
    chunks.push(made);
  }
  return hasPill;
}

function initMarkdown(key, host, source, block, live) {
  const text = String(source || "");
  if (live) {
    const parts = new Text("");
    const chunks = [];
    streamState.set(key, { host, parts, chunks });
    if (text && parts.grow(text)) paintIncremental(host, parts, chunks);
  } else {
    host.innerHTML = body(text);
    if (block) codes(host, block);
    mountFigures(host);
  }
}

// Incrementally grow any streaming markdown container (prose or compaction summary); returns true if new cite pills arrived.
export function growMarkdown(key, text) {
  const held = streamState.get(key);
  if (!held || !held.parts.grow(String(text || ""))) return false;
  return paintIncremental(held.host, held.parts, held.chunks);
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
  tipEl.addEventListener("mouseenter", () => clearTimeout(tipTimer));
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
  return Boolean(held && (held.hasMore || el.scrollWidth > el.clientWidth + 1));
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
  const left = Math.max(margin, Math.min(rect.left, window.innerWidth - tipRect.width - margin));
  let top = rect.top - tipRect.height - 6;
  if (top < margin) top = rect.bottom + 6;
  if (top + tipRect.height > window.innerHeight - margin) {
    top = Math.max(margin, window.innerHeight - tipRect.height - margin);
  }
  tip.style.left = `${left}px`;
  tip.style.top = `${top}px`;
  tip.style.visibility = "";
}

function mountWrap(root, slot, raw) {
  const el = root.querySelector(`[data-ref="${slot}"]`);
  if (!el) return;
  const full = raw == null ? "" : String(raw);
  const lines = full
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  if (!lines.length) {
    el.hidden = true;
    el.textContent = "";
    return;
  }
  const hasMore = lines.length > 1;
  el.hidden = false;
  el.textContent = hasMore ? `${lines[0]} …` : lines[0];
  if (hasMore) el.dataset.more = "1";
  else delete el.dataset.more;

  const firstBind = !wrapSource.has(el);
  wrapSource.set(el, { raw: full, hasMore });
  if (!firstBind) return;
  el.addEventListener("mouseenter", () => {
    if (!tipPinned) showTip(el, false);
  });
  el.addEventListener("mouseleave", () => {
    if (!tipPinned) scheduleHide();
  });
  el.addEventListener("click", (e) => {
    if (!canExpand(el)) return;
    e.stopPropagation();
    if (tipPinned && tipAnchor === el) hideTip();
    else showTip(el, true);
  });
}

// The reader's own line: markdown body plus optional prefix/suffix context wraps.
export function youBox(blockOrText) {
  const node = build("tpl-you");
  const isBlock = blockOrText && typeof blockOrText === "object";
  if (isBlock) settleYou(node, blockOrText);
  ref(node, "body").innerHTML = body(isBlock ? blockText(blockOrText) : String(blockOrText || ""));
  mountFigures(node);
  return node;
}

export function settleYou(node, block) {
  if (!node || !block) return;
  mountWrap(node, "prefix", block.prefix);
  mountWrap(node, "suffix", block.suffix);
}

// A prose body: one-shot for settled history, incremental for streaming.
export function proseBox(source, block = null, live = false) {
  const node = build("tpl-prose");
  initMarkdown(node, node, source, block, live);
  return node;
}

export function settleProse(node, block) {
  if (node && block) codes(node, block);
}

// A thought, folded to one line until opened. When closed (including while streaming), zero markdown parsing or DOM work occurs.
const thoughts = new WeakMap();

function syncThought(node) {
  const held = thoughts.get(node);
  if (!held) return false;
  const host = ref(node, "body");
  if (!held.done) {
    held.done = true;
    initMarkdown(node, host, held.source, held.block, held.live);
    return held.live && Boolean(host.querySelector(".cite-pill"));
  }
  return held.live ? growMarkdown(node, held.source) : false;
}

export function thinkBox(source, block = null, live = false) {
  const node = build("tpl-think");
  thoughts.set(node, { source: String(source || ""), block, live, done: false });
  node.addEventListener("toggle", () => {
    if (node.open) hold(() => syncThought(node));
  });
  node.open = state.fold.think;
  if (node.open) syncThought(node);
  return node;
}

export function growThink(node, text) {
  const held = thoughts.get(node);
  if (!held) return false;
  held.source = String(text || "");
  return node.open ? syncThought(node) : false;
}

export function settleThink(node, block) {
  const held = thoughts.get(node);
  if (!held || !block) return;
  held.block = block;
  if (held.done) codes(node, block);
}

// Unified tool card/line builder for both streaming and settled tool calls.
export function toolBox(spec) {
  return toolView(
    spec.name,
    spec.args,
    spec.intent,
    spec.status,
    spec.result || "",
    spec.took || 0,
    spec.note || "",
    spec.memo || null,
    spec.ok || [],
  );
}

// Update a streaming tool call inside its unit without disturbing the unit footer or user fold state.
export function updateTool(unitNode, spec) {
  const was = unitNode.querySelector(".tool-card, .tool-line");
  if (!was) return;
  restate(was, spec.name, spec.intent, spec.status, spec.took, spec.note, spec.memo);
  if (spec.status !== "running") {
    const made = toolBox(spec);
    if ("open" in made && "open" in was) made.open = was.open;
    was.replaceWith(made);
  }
}

// Compaction summary markdown container, supporting both one-shot and incremental streaming growth.
export function compactBody(source, live = false) {
  const wrap = document.createElement("div");
  wrap.className = "compact-body md";
  const host = document.createElement("div");
  initMarkdown(wrap, host, source, null, live);
  wrap.append(host);
  return wrap;
}
