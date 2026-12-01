// The running round's own pieces: each node built once, and only the piece that grew laid again. Every piece comes
// from a template the shell carries; a stream frame only ever re-reads what it already has.

import { build, ref } from "../../core/template.js";
import { state } from "../../core/store.js";
import { Text, body, numberPills, paint } from "../../render/markdown.js";
import { restate, view } from "../../render/tools.js";
import { noteLine } from "./note.js";
import { source, unit } from "./unit.js";

// A piece's node, built once and kept. A running piece has no block id yet, so it offers copy alone: there is nothing
// below it in the conversation for a rewind to cut.
function viewOf(item) {
  switch (item.type) {
    case "user": {
      const inner = build("tpl-you");
      ref(inner, "body").innerHTML = body(item.text || "");
      return { node: unit(inner, { copy: item.text || "" }) };
    }
    case "text": {
      const inner = build("tpl-prose");
      return { node: unit(inner, { copy: "" }), host: inner, parts: new Text(""), chunks: [], cursor: false };
    }
    case "thinking": {
      const inner = build("tpl-think");
      return {
        node: unit(inner, { copy: "" }),
        host: ref(inner, "body"),
        fold: inner,
        parts: new Text(""),
        chunks: [],
      };
    }
    case "break":
      return { node: build("tpl-break") };
    case "wake":
      return { node: noteLine("notice", "wake", item.text) };
    case "notice":
      return { node: noteLine(item.level, "notice", item.text) };
    default:
      return { node: null, rev: null };
  }
}

// Paint a growing text into its host: the settled runs stay, the open tail alone is replaced. The host is the element
// the paragraph margins apply to, so a run laid into a box would lose them: it is laid here instead.
function paintInto(host, parts, chunks) {
  const tail = parts.tailIndex();
  for (let i = chunks.length - 1; i >= tail; i -= 1) {
    for (const node of chunks[i]) node.remove();
    chunks.pop();
  }
  for (let i = chunks.length; i < parts.segs.length; i += 1) {
    const probe = document.createElement("div");
    probe.innerHTML = paint(parts.segs[i]);
    const made = [...probe.childNodes];
    for (const node of made) host.append(node);
    chunks.push(made);
  }
}

// The shape one live call takes, laid whole.
const callOf = (item) =>
  view(item.name, item.args, item.intent, item.status, item.result, item.took, item.note, item.memo, item.ok);

// The card or line a unit holds.
const shapeOf = (node) => node.querySelector(".tool-card, .tool-line");

// One piece brought up to date; `isTail` is the run the cursor sits on.
function sync(item, isTail) {
  const piece = item.view || (item.view = viewOf(item));
  if (item.type === "text" || item.type === "thinking") {
    if (piece.parts.grow(item.text || "")) {
      paintInto(piece.host, piece.parts, piece.chunks);
      source(piece.node, item.text || "");
    }
    if (item.type === "text" && isTail !== piece.cursor) {
      piece.cursor = isTail;
      piece.host.classList.toggle("cursor", isTail);
    }
    // A thought stands open while the round runs and folds away once it lands, as it always has.
    if (item.type === "thinking") piece.fold.open = state.streaming;
  } else if (item.type === "tool") {
    // A running call is one head's worth of type: its arguments stream in by the thousand, and laying the whole card
    // again for each of them is a page's work each time.
    if (!piece.node) {
      piece.node = unit(callOf(item), {});
      piece.rev = item.rev;
    } else if (piece.rev !== item.rev) {
      const was = shapeOf(piece.node);
      if (was) restate(was, item.name, item.intent, item.status, item.took, item.note, item.memo);
      // The call has landed: the whole shape is laid once more, so its body says what came back.
      if (item.status !== "running") {
        const made = callOf(item);
        made.open = !!was && was.open;
        piece.node.replaceChildren(made);
      }
      piece.rev = item.rev;
    }
  }
  return piece.node;
}

// The live pieces: the round being said now, before it lands as blocks.
export function liveTurn(held) {
  const turn = held.liveNode || (held.liveNode = build("tpl-live"));
  const items = held.live;
  // Only the last text run carries the cursor: the round is still being said, not each paragraph.
  let tail = -1;
  for (let i = 0; i < items.length; i += 1) {
    if (items[i].type === "text") tail = i;
  }
  const kept = new Set();
  for (let i = 0; i < items.length; i += 1) {
    const node = sync(items[i], i === tail);
    if (!node) continue;
    kept.add(node);
    if (turn.children[i] !== node) {
      turn.insertBefore(node, turn.children[i] || null);
    }
  }
  // A piece the round took back — a message that never left — leaves its node behind by identity, not by position:
  // the pieces after it have moved down a place.
  for (const node of [...turn.children]) {
    if (!kept.has(node)) node.remove();
  }
  // The running round settles too, so a page it cites twice wears the number the first of them was given.
  numberPills(turn);
  return turn;
}
