// The transcript: one page of rounds, the live tail, and the one refusal. A page is laid whole, and a stream frame
// then touches the tail alone.

import { at, build, clear } from "../../core/template.js";
import { dismiss, state } from "../../core/store.js";
import { blocks } from "../../core/api.js";
import { numberPills } from "../../render/markdown.js";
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
  const node = unit(thinkBox(said, block), { copy: said, turn: block.turn, block: block.id });
  if (state.streaming) node.querySelector("details").open = true;
  return node;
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

// The words alone, without the wrapper around them: exactly what an echo of another front end says.
export function spoken(held, round) {
  const block = youSaid(held, round);
  if (!block) return "";
  return String(block.content || block.text || "");
}

// One round as it stands: a compaction says so, then every block it owns, oldest first.
export function turnNode(held, round) {
  const turn = build("tpl-turn");
  turn.dataset.turn = String(round.turn);
  if (round.compact) turn.querySelector('[data-ref="who"]').hidden = false;
  for (const { block, paired } of blocksOf(held, round)) {
    const laid = blockView(block, paired);
    if (laid) turn.append(laid);
  }
  // The model's numbers stand as it wrote them until the whole round is laid: only then is every address seen.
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

// Whether the live tail already says this round. The server writes a round's opening block the moment it starts, so
// the landed copy below the tail would say that same user line a second time.
function saying(held, round) {
  if (round.turn === held.liveTurn && held.live.length) return true;
  const opening = held.live.find((item) => item.type === "user");
  if (!opening || !held.busy) return false;
  const newest = held.structure[held.structure.length - 1];
  return newest === round && spoken(held, round) === opening.text;
}

// One page: the rounds of the span from the node cache, the live tail under them, the one refusal, and where a rewind
// left the conversation.
export function draw() {
  const chat = at("chat");
  const held = state.session;
  if (!held) return;
  const kept = chat.scrollHeight;
  const top = chat.scrollTop;
  const pinned = state.pinned;
  const sheet = clear(at("sheet"));
  if (!held.structure.length && !held.live.length) {
    const empty = document.createElement("div");
    empty.className = "empty";
    empty.textContent = "this session is empty — say something";
    sheet.append(empty);
  }
  const rounds = slice(held).filter((round) => !saying(held, round));
  for (const round of rounds) {
    let node = held.view.get(round.turn);
    if (!node) {
      node = loaded(held, round) ? turnNode(held, round) : gap(held, round);
      held.view.set(round.turn, node);
    }
    sheet.append(node);
  }
  // What the reading column holds, for the next scroll to read without asking the page.
  held.heads = rounds.map((round) => ({
    turn: round.turn,
    node: held.view.get(round.turn),
  }));
  if (held.live.length) {
    // The live round keeps its own nodes: only what grew is laid again.
    sheet.append(liveTurn(held));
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
  }
  // Where the cut left the conversation: one line under the transcript, gone as soon as a round opens.
  if (held.rewound) sheet.append(noteLine("notice", "rewind", held.rewound));
  scheduleTrim(held);
  if (pinned) settle(chat, chat.scrollHeight);
  else if (chat.scrollHeight > kept) {
    settle(chat, top + (chat.scrollHeight - kept));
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
  if (!held.live.length) {
    if (held.liveNode && held.liveNode.parentNode === sheet) {
      held.liveNode.remove();
    }
    held.liveNode = null;
    return;
  }
  const node = liveTurn(held);
  // The live round stands above the one refusal, wherever the refusal is: a refusal that arrived over a running
  // round does not put the round under it.
  if (node.parentNode !== sheet) {
    const anchor = held.refusalNode;
    sheet.insertBefore(node, anchor && anchor.parentNode === sheet ? anchor : null);
  }
  if (state.pinned) settle(at("chat"), at("chat").scrollHeight);
}
