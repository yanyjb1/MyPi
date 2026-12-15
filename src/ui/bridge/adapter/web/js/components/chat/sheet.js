// Single-axis transcript renderer: every round owns one lightweight `<section class="turn">` slot on the axis;
// an IntersectionObserver materializes rounds as they enter the viewport buffer and dehydrates offscreen rounds
// back to their exact measured height, while streaming rounds grow and settle in place.

import { at, build } from "../../core/template.js";
import { announce, dismiss, state } from "../../core/store.js";
import { settle } from "../../core/view.js";
import { blocks } from "../../core/api.js";
import { numberPills } from "../../render/markdown.js";
import { blockText, spokenText, tally } from "../../core/format.js";
import {
  compactBody,
  growMarkdown,
  growThink,
  proseBox,
  settleProse,
  settleThink,
  settleYou,
  thinkBox,
  toolBox,
  updateTool,
  youBox,
} from "./body.js";
import { emptyRootFork, forksOf } from "./branches.js";
import { attachMeta, branchNav, source, unit } from "./unit.js";
import { noteLine } from "./note.js";
import { heightOf, loaded, trim } from "./window.js";

const KIND_MAP = {
  user: "user",
  assistant: "text",
  reasoning: "thinking",
  tool_request: "tool",
  wake: "wake",
};

let trimTimer = 0;
let renderedSession = null;
let lastForks = null;
let trailStamp = "";
let shell = null;
let observer = null;
const nearTurns = new Set();

function ensureShell() {
  const root = at("sheet");
  if (shell && shell.root === root && shell.axis.parentNode === root) return shell;
  root.textContent = "";
  const axis = document.createElement("div");
  axis.className = "axis-body";
  const trail = document.createElement("div");
  trail.className = "sheet-trail";
  root.append(axis, trail);
  shell = { root, axis, trail };
  trailStamp = "";
  return shell;
}

function hydrateOrFetch(held, round, node, forks, missing) {
  if (round.items || loaded(held, round)) {
    hydrateSlot(held, round, node, forks);
  } else if (round.ranges && round.ranges.length) {
    node.dataset.state = "loading";
    for (const r of round.ranges) missing.push(r);
  }
}

function ensureObserver() {
  if (observer) return observer;
  observer = new IntersectionObserver(
    (entries) => {
      const held = state.session;
      if (!held) return;
      const missing = [];
      const forks = forksOf(held);
      const now = Date.now();
      for (const entry of entries) {
        const node = entry.target;
        const turn = Number(node.dataset.turn);
        const round = Number.isFinite(turn) ? findRound(held, turn) : null;
        if (!round) continue;
        if (entry.isIntersecting) {
          nearTurns.add(turn);
          round.seenAt = now;
          if (node.dataset.state !== "ready") hydrateOrFetch(held, round, node, forks, missing);
        } else {
          nearTurns.delete(turn);
          if (node.dataset.state === "ready" && !round.streaming && !round.items) dehydrateSlot(round, node);
        }
      }
      if (missing.length) blocks(held.id, missing);
      scheduleTrim(held);
    },
    { root: at("chat"), rootMargin: "1000px 0px" },
  );
  return observer;
}

function findRound(held, turn) {
  for (let i = held.structure.length - 1; i >= 0; i -= 1) {
    if (held.structure[i].turn === turn) return held.structure[i];
  }
  return null;
}

export function clearMounted(held) {
  if (!held) return;
  for (const node of held.mounted.values()) {
    if (observer) observer.unobserve(node);
    node.remove();
  }
  held.mounted.clear();
  nearTurns.clear();
}

function blocksOf(held, round) {
  const found = [];
  for (const [lo, hi] of round.ranges || []) {
    for (let id = lo; id <= hi; id += 1) {
      const block = held.blocks.get(id);
      if (block) found.push({ ...block, turn: round.turn });
    }
  }
  const answers = new Map();
  for (const block of found) {
    if (block.kind === "tool_result" && block.call_id) answers.set(block.call_id, block);
  }
  const visible = [];
  for (const block of found) {
    if (block.kind === "todo" || block.kind === "tool_result") continue;
    const paired = block.kind === "tool_request" && block.call_id ? answers.get(block.call_id) || null : null;
    visible.push({ block, paired });
  }
  return visible;
}

// The user's own words in a round, once its blocks are here: what the dial reads.
export function said(held, round) {
  for (const [lo, hi] of round.ranges || []) {
    for (let id = lo; id <= hi; id += 1) {
      const block = held.blocks.get(id);
      if (block && block.kind === "user") return spokenText(block);
    }
  }
  const first = round && round.items && round.items.find((one) => one.type === "user");
  return first ? String(first.text || "") : "";
}

function blockView(block, paired, forks) {
  const fork = (forks && (forks.get(block.id) || (paired && forks.get(paired.id)))) || null;
  const text = blockText(block);
  switch (block.kind) {
    case "user":
      return unit(youBox(block), { copy: text, turn: block.turn, block: block.id, fork });
    case "wake":
      return noteLine("notice", "wake", block.text || block.content);
    case "assistant":
      return unit(proseBox(text, block, false), { copy: text, turn: block.turn, block: block.id, fork });
    case "reasoning":
      return unit(thinkBox(text, block, false), { copy: text, turn: block.turn, block: block.id, fork });
    case "tool_request": {
      const ok = paired && Array.isArray(paired.ok) ? paired.ok : [];
      const failed = ok.some((item) => item && item.ok === false);
      const spec = {
        name: block.name,
        args: block.args,
        intent: block.intent,
        status: paired ? (failed ? "failed" : "done") : "running",
        result: paired ? paired.result : "",
        took: paired ? paired.duration_ms : 0,
        note: "",
        memo: paired ? paired.memo : block.memo,
        ok,
      };
      return unit(toolBox(spec), { turn: block.turn, block: paired ? paired.id : block.id, fork });
    }
    default:
      return unit(proseBox(text, block, false), { turn: block.turn, block: block.id, fork });
  }
}

function createStreamPiece(item) {
  switch (item.type) {
    case "user": {
      const inner = youBox(item.text || "");
      return { node: unit(inner, { copy: item.text || "" }), inner };
    }
    case "text": {
      const inner = proseBox("", null, true);
      return { node: unit(inner, { copy: "" }), inner };
    }
    case "thinking": {
      const inner = thinkBox("", null, true);
      return { node: unit(inner, { copy: "" }), inner };
    }
    case "tool":
      return { node: unit(toolBox(item), {}), inner: null, rev: item.rev };
    case "wake":
      return { node: noteLine("notice", "wake", item.text), inner: null };
    case "notice":
      return { node: noteLine(item.level, "notice", item.text), inner: null };
    default:
      return { node: null, inner: null };
  }
}

function syncStreamPiece(item) {
  const piece = item.view || (item.view = createStreamPiece(item));
  if (item.type === "text" || item.type === "thinking") {
    const text = item.text || "";
    const pill = item.type === "text" ? growMarkdown(piece.inner, text) : growThink(piece.inner, text);
    source(piece.node, text);
    return pill;
  }
  if (item.type === "tool" && piece.rev !== item.rev) {
    updateTool(piece.node, item);
    piece.rev = item.rev;
  }
  return false;
}

function banner(text) {
  const row = document.createElement("div");
  row.className = "compact-banner";
  row.textContent = text || "";
  return row;
}

function closeLabel(mark) {
  if (mark.before && mark.after) return `compacted · ${tally(mark.before)} -> ${tally(mark.after, true)}`;
  if (mark.after) return `compacted · ${tally(mark.after, true)}`;
  return "compacted";
}

function fillCompactSettled(held, round, turn) {
  turn.textContent = "";
  turn.classList.add("compaction");
  delete turn.dataset.live;
  const mark = held.marks.get(round.turn) || {};
  const openBanner = banner("compaction started");
  openBanner.hidden = !mark.before;
  const fold = document.createElement("div");
  fold.className = "compact-fold";
  fold.dataset.open = state.fold.tools ? "1" : "0";
  const bar = document.createElement("button");
  bar.type = "button";
  bar.className = "compact-bar";
  bar.textContent = "summary";
  bar.addEventListener("click", () => {
    fold.dataset.open = fold.dataset.open === "1" ? "0" : "1";
  });
  const hit = blocksOf(held, round).find(({ block }) => block.kind === "assistant");
  fold.append(bar, compactBody(hit ? blockText(hit.block) : "", false));
  const bottom = banner(closeLabel(mark));
  bottom.classList.add("closing");
  turn.append(openBanner, fold, bottom);
  numberPills(turn);
}

function fillCompactLive(round, turn) {
  turn.classList.add("compaction");
  turn.dataset.live = "1";
  let bodyWrap = turn.querySelector(".compact-body");
  if (!bodyWrap) {
    turn.textContent = "";
    bodyWrap = compactBody("", true);
    turn.append(banner("compaction started"), bodyWrap);
  }
  const text = (round.items || [])
    .filter((item) => item.type === "text")
    .map((item) => item.text)
    .join("");
  if (growMarkdown(bodyWrap, text)) numberPills(turn);
}

function rangesKey(round) {
  return (round.ranges || []).map(([lo, hi]) => `${lo}-${hi}`).join(",");
}

function fillSettled(held, round, turn, forks) {
  turn.dataset.ranges = rangesKey(round);
  if (round.compact) {
    fillCompactSettled(held, round, turn);
    return;
  }
  turn.textContent = "";
  turn.classList.remove("compaction");
  delete turn.dataset.live;
  for (const { block, paired } of blocksOf(held, round)) {
    const laid = blockView(block, paired, forks);
    if (laid) turn.append(laid);
  }
  numberPills(turn);
}

function syncStreamingTurn(round, turn) {
  if (round.compact) {
    fillCompactLive(round, turn);
    return;
  }
  turn.dataset.live = "1";
  const items = round.items || [];
  const kept = new Set();
  let needPills = false;
  for (let i = 0; i < items.length; i += 1) {
    if (syncStreamPiece(items[i])) needPills = true;
    const node = items[i].view && items[i].view.node;
    if (!node) continue;
    kept.add(node);
    if (turn.children[i] !== node) turn.insertBefore(node, turn.children[i] || null);
  }
  for (const child of [...turn.children]) {
    if (!kept.has(child)) child.remove();
  }
  if (needPills) numberPills(turn);
}

// Attach settled block metadata (ids, rewind/fork buttons, syntax highlighting, user wraps) onto live DOM in place.
function settleTurnInPlace(held, round, turn, forks) {
  if (round.compact) {
    if (!round.streaming && loaded(held, round)) {
      round.items = null;
      fillCompactSettled(held, round, turn);
    }
    return;
  }
  const entries = blocksOf(held, round);
  const liveItems = (round.items || []).filter((item) => item.type !== "notice");
  const canSettle =
    entries.length <= liveItems.length &&
    (!round.streaming ? entries.length === liveItems.length : true) &&
    entries.every((e, i) => KIND_MAP[e.block.kind] === liveItems[i].type);

  if (!canSettle) {
    if (!round.streaming && loaded(held, round)) {
      round.items = null;
      fillSettled(held, round, turn, forks);
    }
    return;
  }

  for (let i = 0; i < entries.length; i += 1) {
    const { block, paired } = entries[i];
    const item = liveItems[i];
    const piece = item.view;
    const id = paired ? paired.id : block.id;
    if (!piece || !piece.node) continue;
    const fork = (forks && (forks.get(block.id) || (paired && forks.get(paired.id)))) || null;
    if (item.settledId === id) {
      if (fork && block.kind !== "wake") attachMeta(piece.node, { fork });
      continue;
    }
    if (block.kind !== "wake") attachMeta(piece.node, { turn: round.turn, block: id, fork });
    if (block.kind === "user") settleYou(piece.inner, block);
    else if (block.kind === "assistant") settleProse(piece.inner, block);
    else if (block.kind === "reasoning") settleThink(piece.inner, block);
    item.settledId = id;
  }

  if (!round.streaming && loaded(held, round)) {
    delete turn.dataset.live;
    turn.dataset.ranges = rangesKey(round);
    round.items = null;
  }
}

function createSlot(round) {
  const node = build("tpl-turn");
  node.dataset.turn = String(round.turn);
  node.dataset.state = "hollow";
  node.style.minHeight = heightOf(round) + "px";
  return node;
}

function hydrateSlot(held, round, node, forks) {
  node.style.minHeight = "";
  node.dataset.state = "ready";
  if (round.items) {
    syncStreamingTurn(round, node);
    if (round.ranges && round.ranges.length && loaded(held, round)) settleTurnInPlace(held, round, node, forks);
  } else {
    fillSettled(held, round, node, forks);
  }
}

function dehydrateSlot(round, node) {
  const h = node.offsetHeight;
  if (h > 0) round.height = h;
  node.style.minHeight = heightOf(round) + "px";
  node.textContent = "";
  node.dataset.state = "hollow";
}

function closableNote(level, kind, text, close) {
  const line = noteLine(level, kind, text);
  const x = document.createElement("button");
  x.className = "icon";
  x.textContent = "×";
  x.addEventListener("click", close);
  line.append(x);
  return line;
}

function syncTrail(held, trail) {
  const empty = !held.structure.length;
  const rootFork = empty ? emptyRootFork(held) : null;
  const stamp = JSON.stringify([
    held.id,
    empty,
    rootFork ? [rootFork.index, rootFork.total, rootFork.prev, rootFork.next] : null,
    (held.notices || []).map((n) => n.text),
    state.refusal || "",
    held.rewound || "",
  ]);
  if (stamp === trailStamp) return;
  trailStamp = stamp;
  trail.textContent = "";

  if (empty) {
    const box = document.createElement("div");
    box.className = "empty";
    box.textContent = "this session is empty — say something";
    if (rootFork) box.append(branchNav(rootFork));
    trail.append(box);
  }
  for (const item of held.notices || []) {
    trail.append(
      closableNote("error", "notice", item.text, () => {
        held.notices = held.notices.filter((one) => one !== item);
        announce("sheet");
      }),
    );
  }
  if (state.refusal) trail.append(closableNote("error", "refused", state.refusal, dismiss));
  if (held.rewound) {
    trail.append(
      closableNote("notice", "rewind", held.rewound, () => {
        held.rewound = null;
        announce("sheet");
      }),
    );
  }
}

function hasForkChange(round, node, forks) {
  if (node.querySelector(".branch-nav")) return true;
  if (!forks || !forks.size) return false;
  for (const [lo, hi] of round.ranges || []) {
    for (const id of forks.keys()) {
      if (lo <= id && id <= hi) return true;
    }
  }
  return false;
}

// Sync the single axis of turn slots, hydrate visible/tail rounds, settle landed blocks in place, and update the trail.
export function draw() {
  const held = state.session;
  if (!held) return;
  const chat = at("chat");
  const { axis, trail } = ensureShell();
  const obs = ensureObserver();

  if (renderedSession !== held.id) {
    for (const child of [...axis.children]) {
      if (observer) observer.unobserve(child);
      child.remove();
    }
    held.mounted.clear();
    nearTurns.clear();
    renderedSession = held.id;
    lastForks = null;
    trailStamp = "";
  }

  const list = held.structure;
  const forks = forksOf(held);
  const forksChanged = forks !== lastForks;
  lastForks = forks;
  const aliveTurns = new Set();
  const missingRanges = [];
  const tailStart = Math.max(0, list.length - 8);

  for (let i = 0; i < list.length; i += 1) {
    const round = list[i];
    aliveTurns.add(round.turn);
    let node = held.mounted.get(round.turn);
    if (!node) {
      node = createSlot(round);
      held.mounted.set(round.turn, node);
      obs.observe(node);
    }
    if (axis.children[i] !== node) axis.insertBefore(node, axis.children[i] || null);

    const shouldShow = nearTurns.has(round.turn) || Boolean(round.items) || (state.pinned && i >= tailStart);
    if (shouldShow) {
      round.seenAt = Date.now();
      if (node.dataset.state !== "ready") {
        hydrateOrFetch(held, round, node, forks, missingRanges);
      } else if (round.items) {
        syncStreamingTurn(round, node);
        if (round.ranges && round.ranges.length && loaded(held, round)) settleTurnInPlace(held, round, node, forks);
      } else if (
        loaded(held, round) &&
        (node.dataset.live === "1" ||
          node.dataset.ranges !== rangesKey(round) ||
          (forksChanged && hasForkChange(round, node, forks)))
      ) {
        fillSettled(held, round, node, forks);
      }
    } else if (round.items && !round.streaming && loaded(held, round)) {
      round.items = null;
    }
  }

  for (const [turn, node] of [...held.mounted.entries()]) {
    if (aliveTurns.has(turn)) continue;
    if (observer) observer.unobserve(node);
    node.remove();
    held.mounted.delete(turn);
    nearTurns.delete(turn);
  }

  if (axis.children.length !== held.mounted.size) {
    const tracked = new Set(held.mounted.values());
    for (const child of [...axis.children]) {
      if (tracked.has(child)) continue;
      if (observer) observer.unobserve(child);
      child.remove();
    }
  }

  syncTrail(held, trail);

  if (missingRanges.length) blocks(held.id, missingRanges);
  if (state.pinned) settle(chat, chat.scrollHeight);
  scheduleTrim(held);
}

export function hydrateTurn(turn) {
  const held = state.session;
  if (!held) return null;
  const round = findRound(held, turn);
  const node = held.mounted.get(turn);
  if (!round || !node) return null;
  nearTurns.add(turn);
  if (node.dataset.state !== "ready" && (round.items || loaded(held, round))) {
    hydrateSlot(held, round, node, forksOf(held));
  }
  return node;
}

export function tail() {
  const held = state.session;
  if (!held) return;
  const round = held.structure[held.structure.length - 1];
  if (!round || !round.items) return;
  const node = held.mounted.get(round.turn);
  if (!node || node.dataset.state !== "ready") {
    draw();
    return;
  }
  syncStreamingTurn(round, node);
  if (state.pinned) {
    const chat = at("chat");
    settle(chat, chat.scrollHeight);
  }
}

function scheduleTrim(held) {
  clearTimeout(trimTimer);
  trimTimer = setTimeout(() => trim(held), 250);
}
