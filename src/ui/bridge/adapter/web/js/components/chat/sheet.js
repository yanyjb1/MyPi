// The transcript: one page of rounds, the live tail, and the one refusal. A page is laid whole, and a stream frame
// then touches the tail alone.

import { at, build } from "../../core/template.js";
import { announce, dismiss, state } from "../../core/store.js";
import { blocks } from "../../core/api.js";
import { numberPills, body } from "../../render/markdown.js";
import { mount as mountFigures } from "../../render/figures.js";
import { tally } from "../../core/format.js";
import { view } from "../../render/tools.js";
import { youBox, proseBox, thinkBox } from "./body.js";
import { unit } from "./unit.js";
import { noteLine } from "./note.js";
import { loaded, slice, trim, watched } from "./window.js";
import { liveTurn } from "./live.js";

let trimTimer = 0;

// Set while the page moves itself, so its own scroll write is never read back as the reader scrolling.
let moving = false;

export const moved = () => moving;

export function settle(chat, where) {
  moving = true;
  chat.scrollTop = where;
  requestAnimationFrame(() => {
    moving = false;
  });
}

// The reader's own line: the words as markdown in their own box, the context around them, and the action row under it.
function you(block) {
  const node = unit(youBox(block), {
    copy: String(block.content || block.text || ""),
    turn: block.turn,
    block: block.id,
  });
  return node;
}

// A block whose body is markdown, laid as HTML wherever it stands.
function prose(block) {
  const said = block.content || block.text || "";
  return unit(proseBox(said, block), { copy: said, turn: block.turn, block: block.id });
}

// A thinking block, rendered in muted prose and folded to one line.
function thinking(block) {
  const said = block.content || block.text || "";
  return unit(thinkBox(said, block), { copy: said, turn: block.turn, block: block.id });
}

// One tool call, as the shape its own name takes, and the result that answered it when the call has landed. The card is
// what a rewind keeps whole, so it stops at that result; a call still running stops at its own request.
function tool(block, answer) {
  const items = answer && Array.isArray(answer.ok) ? answer.ok : [];
  const failed = items.some((item) => item && item.ok === false);
  const call = view(
    block.name,
    block.args,
    block.intent,
    answer ? (failed ? "failed" : "done") : "running",
    answer ? answer.result : "",
    answer ? answer.duration_ms : 0,
    "",
    answer ? answer.memo : block.memo,
    items,
  );
  return unit(call, { turn: block.turn, block: answer ? answer.id : block.id });
}

// One landed block: a request with its result, or one of the message bodies.
function blockView(block, paired) {
  switch (block.kind) {
    case "user":
      return you(block);
    case "wake":
      return noteLine("notice", "wake", block.text || block.content);
    case "assistant":
      return prose(block);
    case "reasoning":
      return thinking(block);
    case "todo":
      return null;
    case "tool_request":
      return tool(block, paired);
    case "tool_result":
      // The result stands inside the card its own request lays.
      return null;
    default:
      return unit(proseBox(String(block.content || block.text || ""), block), { turn: block.turn, block: block.id });
  }
}

// The blocks of one round, oldest first, each tool request carrying the result that answered it. Every block learns the
// round it belongs to here, since a rewind names the round as well as the block.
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
    if (block.kind === "tool_result" && block.call_id) {
      answers.set(block.call_id, block);
    }
  }
  return found.map((block) => {
    if (block.kind === "tool_request" && block.call_id && answers.has(block.call_id)) {
      return { block, paired: answers.get(block.call_id) };
    }
    return { block, paired: null };
  });
}

// The user's own block in a round, once its blocks are here.
function youSaid(held, round) {
  for (const [lo, hi] of round.ranges || []) {
    for (let id = lo; id <= hi; id += 1) {
      const block = held.blocks.get(id);
      if (block && block.kind === "user") return block;
    }
  }
  return null;
}

// The user's own words in a round, once its blocks are here: what a jump list says.
export function said(held, round) {
  const block = youSaid(held, round);
  if (!block) return "";
  return String(block.prefix || "") + String(block.content || block.text || "");
}

// One round as it stands: a compaction draws as two banners around its summary, every other round as its blocks.
export function turnNode(held, round) {
  if (round.compact) return compactNode(held, round);
  const turn = build("tpl-turn");
  turn.dataset.turn = String(round.turn);
  for (const { block, paired } of blocksOf(held, round)) {
    const laid = blockView(block, paired);
    if (laid) turn.append(laid);
  }
  // The model's numbers stand as it wrote them until the whole round is laid: only then is every address seen.
  numberPills(turn);
  return turn;
}

// A compaction round: an opening banner, the summary folded to one bar, then the closing banner with the figures.
function compactNode(held, round) {
  const turn = build("tpl-turn");
  turn.dataset.turn = String(round.turn);
  turn.classList.add("compaction");
  const mark = held.marks.get(round.turn) || {};
  const top = banner("compaction started");
  top.hidden = !mark.before;
  const bottom = banner(closeLabel(mark));
  bottom.classList.add("closing");
  turn.append(top, summaryOf(held, round), bottom);
  numberPills(turn);
  return turn;
}

// One horizontal banner a side of the round wears: a bare label row, drawn only when it has a word.
function banner(text) {
  const row = document.createElement("div");
  row.className = "compact-banner";
  row.textContent = text || "";
  return row;
}

// `compacted`, with the two figures when this page measured them: the context before and the estimate it left.
function closeLabel(mark) {
  if (mark.before && mark.after) return `compacted · ${tally(mark.before)} -> ${tally(mark.after, true)}`;
  if (mark.after) return `compacted · ${tally(mark.after, true)}`;
  return "compacted";
}

// The summary: one horizontal bar when folded, the markdown laid under it when opened.
function summaryOf(held, round) {
  const fold = document.createElement("div");
  fold.className = "compact-fold";
  fold.dataset.open = state.fold.tools ? "1" : "0";
  const bar = document.createElement("button");
  bar.type = "button";
  bar.className = "compact-bar";
  bar.textContent = "summary";
  const said = document.createElement("div");
  said.className = "compact-body md";
  said.append(textOf(round, held));
  bar.addEventListener("click", () => {
    fold.dataset.open = fold.dataset.open === "1" ? "0" : "1";
  });
  fold.append(bar, said);
  return fold;
}

// The summary's own words: the round's assistant block, its user block being the instruction that drew it.
function textOf(round, held) {
  let said = "";
  for (const { block } of blocksOf(held, round)) {
    if (block.kind === "assistant") {
      said = block.content || block.text || "";
      break;
    }
  }
  const box = document.createElement("div");
  box.innerHTML = body(said);
  mountFigures(box);
  return box;
}

// The running compaction's strip: an opening banner and the summary as it arrives, no figures until it closes.
function liveCompact(held) {
  const turn = build("tpl-turn");
  turn.classList.add("compaction", "live");
  turn.append(banner("compaction started"));
  const said = document.createElement("div");
  said.className = "compact-body md";
  const box = document.createElement("div");
  box.innerHTML = body(
    held.live
      .filter((item) => item.type === "text")
      .map((item) => item.text)
      .join(""),
  );
  mountFigures(box);
  said.append(box);
  turn.append(said);
  numberPills(turn);
  return turn;
}

// A round whose body has not been read: one quiet line, and a click or a glance at it reads it.
function gap(held, round) {
  const node = build("tpl-gap");
  node.dataset.turn = String(round.turn);
  const asked = async () => {
    if (node.dataset.asked === "1") return;
    node.dataset.asked = "1";
    try {
      await blocks(held.id, round.ranges || []);
    } catch {
      // A read that did not land leaves the round askable: a mark that stayed would leave this round blank for good.
      delete node.dataset.asked;
      return;
    }
    held.view.delete(round.turn);
    draw();
  };
  node.addEventListener("click", asked);
  watched.observe(node, asked);
  return node;
}

// One page: the rounds of the span from the node cache, the live tail under them, the one refusal, and where a rewind
// left the conversation.
export function draw() {
  const chat = at("chat");
  const held = state.session;
  if (!held) return;
  const pinned = state.pinned;
  const sheet = at("sheet");
  let anchor = null;
  if (!pinned) {
    const topEdge = chat.getBoundingClientRect().top;
    for (const row of held.heads || []) {
      const node = row.node;
      if (node && node.parentNode === sheet && node.getBoundingClientRect().bottom > topEdge) {
        anchor = { turn: row.turn, top: node.getBoundingClientRect().top };
        break;
      }
    }
  }
  // 这一页该在场的每个顶层节点，收进这个集；不在集的旧节点在末尾一并撤掉。
  const here = new Set();
  const rounds = slice(held);
  for (const round of rounds) {
    // A compaction this page is still writing stands as the live strip below; its landed copy waits for the receipt.
    if (held.live.length && held.compacting && held.compacting.turn === round.turn) continue;
    let node = held.view.get(round.turn);
    if (node && node.dataset.provisional) {
      // A provisional node came from the live stream: once its blocks are in hand it gives way to the real one, rewind and all.
      if (loaded(held, round)) {
        node = turnNode(held, round);
        held.view.set(round.turn, node);
      }
    } else if (!node) {
      node = loaded(held, round) ? turnNode(held, round) : gap(held, round);
      held.view.set(round.turn, node);
    }
    // 已经挂着的原地不动；新节点先挂上，落位交给下面的核对。
    if (node.parentNode !== sheet) sheet.append(node);
    here.add(node);
  }
  // What the reading column holds, for the next scroll to read without asking the page.
  held.heads = rounds.map((round) => ({
    turn: round.turn,
    node: held.view.get(round.turn),
  }));
  if (!held.structure.length && !held.live.length) {
    const empty = document.createElement("div");
    empty.className = "empty";
    empty.textContent = "this session is empty — say something";
    sheet.append(empty);
    here.add(empty);
  }
  if (held.live.length) {
    // A compaction writes no ordinary stream: its running round is a banner around the summary as it stands.
    const node = held.compacting ? liveCompact(held) : liveTurn(held);
    if (node.parentNode !== sheet) sheet.append(node);
    here.add(node);
  }
  // Persistent error notices from the stream, each closable by the user.
  for (const item of held.notices || []) {
    const line = noteLine("error", "notice", item.text);
    const close = document.createElement("button");
    close.className = "icon";
    close.textContent = "×";
    close.addEventListener("click", () => {
      held.notices = held.notices.filter((one) => one !== item);
      announce("sheet");
    });
    line.append(close);
    sheet.append(line);
    here.add(line);
  }
  held.refusalNode = null;
  if (state.refusal) {
    const line = noteLine("error", "refused", state.refusal);
    const close = document.createElement("button");
    close.className = "icon";
    close.textContent = "×";
    close.addEventListener("click", dismiss);
    line.append(close);
    sheet.append(line);
    held.refusalNode = line;
    here.add(line);
  }
  // Where the cut left the conversation: one line under the transcript, closable like a refusal.
  if (held.rewound) {
    const line = noteLine("notice", "rewind", held.rewound);
    const close = document.createElement("button");
    close.className = "icon";
    close.textContent = "×";
    close.addEventListener("click", () => {
      held.rewound = null;
      announce("sheet");
    });
    line.append(close);
    sheet.append(line);
    here.add(line);
  }
  for (const child of [...sheet.children]) {
    if (!here.has(child)) child.remove();
  }
  // 头部按 turn 顺序排在活尾巴之前，只在错位时搬动，绝不重排没变的节点。
  const headSet = new Set(held.heads.map((row) => row.node));
  const trail = [...sheet.children].filter((child) => !headSet.has(child));
  let after = trail[0] || null;
  for (let i = held.heads.length - 1; i >= 0; i -= 1) {
    const node = held.heads[i].node;
    if (!node || node.parentNode !== sheet) continue;
    if (node.nextSibling !== after) sheet.insertBefore(node, after);
    after = node;
  }
  scheduleTrim(held);
  if (pinned) settle(chat, chat.scrollHeight);
  else if (anchor) {
    const node = held.view.get(anchor.turn);
    if (node && node.parentNode === sheet) {
      const delta = node.getBoundingClientRect().top - anchor.top;
      if (delta) settle(chat, chat.scrollTop + delta);
    }
  }
}

function scheduleTrim(held) {
  clearTimeout(trimTimer);
  trimTimer = setTimeout(() => trim(held), 250);
}

// The live tail alone: the only part a stream frame touches, and inside it only the piece that grew.
export function tail() {
  const held = state.session;
  if (!held) return;
  const sheet = at("sheet");
  const node = held.compacting ? liveCompact(held) : liveTurn(held);
  if (held.compacting) {
    // The strip is laid whole each frame: it is replaced, not grown a piece at a time like an ordinary round.
    const old = sheet.querySelector(".turn.compaction.live");
    if (old && old.parentNode === sheet) sheet.replaceChild(node, old);
    else sheet.append(node);
  } else if (node.parentNode !== sheet) {
    const anchor = held.refusalNode;
    sheet.insertBefore(node, anchor && anchor.parentNode === sheet ? anchor : null);
  }
  if (state.pinned) settle(at("chat"), at("chat").scrollHeight);
}
