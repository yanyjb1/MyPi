// Every frame the bridge pushes, folded into one conversation's own memory: a piece of a round still being said, a
// bill that landed with it, or a round that closed and became rows.

import { bill, blocks, open, reason, refresh } from "../../core/api.js";
import { announce, state } from "../../core/store.js";
import { takeHead, yieldQueue } from "../composer/talk.js";
import { enter } from "./list.js";
import { loaded } from "./window.js";

// Remove transient (non-error) notices from the live turn when the next block or notice arrives.
function dropShortNotices(held) {
  const before = held.live.length;
  if (!before) return false;
  held.live = held.live.filter((one) => one.type !== "notice");
  return held.live.length !== before;
}

export function absorb(held, frame) {
  if (frame.kind !== "stream") return;
  const payload = frame.payload || {};
  if (payload.session != null && payload.session !== held.id) return;
  // The round this stream is saying: its landed copy is not drawn beside it.
  if (payload.turn != null) held.liveTurn = payload.turn;
  if (frame.name === "notice") {
    const level = (payload.text && payload.text.kind) || "notice";
    const text = reason(payload.text);
    if (level === "error") {
      held.notices.push({ text });
      announce("sheet");
    } else {
      dropShortNotices(held);
      held.live.push({ type: "notice", level, text });
      announce("tail");
    }
    return;
  }
  if (frame.name === "signal") {
    if (payload.signal === "rewind") {
      if (payload.session != null && payload.session !== held.id) enter(payload.session);
      else open(held.id);
    } else if (payload.signal === "name") refresh();
    else if (payload.signal === "model" || payload.signal === "cwd") {
      open(held.id).then(() => {
        if (state.active === held.id) announce("capsule");
      });
    } else if (payload.signal === "compact") {
      // Another front end opened a compaction: mark the round live and take the context as it stands before it folds.
      held.compacting = { turn: payload.turn, before: null, after: null };
      announce();
      bill(held.id).then(() => {
        const live = held.compacting;
        if (live && live.turn === payload.turn && held.usage) live.before = held.usage.context;
      });
    } else if (payload.signal === "user" || payload.signal === "mailbox") {
      dropShortNotices(held);
      // Another writer sent a message: return any unsent local queue lines back to the compose box.
      if (payload.text) {
        yieldQueue(held);
        echo(held, payload.text);
      } else {
        // A queued line opening takes one line off the composer's queue and mirrors the next head.
        const opened = takeHead(held);
        if (opened) {
          held.live.push({ type: "user", text: opened });
          announce();
        }
      }
    }
    return;
  }
  // A lap's bill rides the last piece it wrote, and a zeroed one is a fact the provider states rather than a bill:
  // a quote lands once a lap, and that is when the drawer's figures and the ring are due again.
  if (payload.usage && payload.usage.prompt > 0) bill(held.id);
  // The round closed: its rows are blocks now, so the composer that showed it running lets go too.
  if (payload.ranges) {
    // The receipt that ends the turn takes the live pieces away; a batch receipt is the same handover for the rows it names, while the rest of the round still streams.
    if (payload.closed !== false) {
      closed(held, payload);
      state.streaming = false;
    } else {
      stored(held, payload);
    }
    announce();
    return;
  }
  // The first piece of a round arms the composer's stop, so the page is laid whole; every piece after it moves the tail alone.
  announce(piece(held, payload) ? "all" : "tail");
}

// A message another front end sent into this conversation: a user line of its own from the first frame.
function echo(held, text) {
  if (!text) return;
  held.live.push({ type: "user", text: String(text) });
  // A whole page, not the tail: the round this line belongs to may already be laid below it, and the page is what
  // takes that copy away.
  announce();
}

// A round starting over: no live piece of the last one is still in hand.
export function forget() {
  calls.clear();
}

// One live piece: text grows its own row, thinking grows the last one, calls grow by id. Whether this piece opened
// the round is what the caller says the page with.
function piece(held, payload) {
  dropShortNotices(held);
  const started = !held.busy;
  held.busy = true;
  // A new round is what a rewind's own line was waiting for: the conversation moved on.
  if (started) {
    held.rewound = null;
  }
  state.streaming = true;
  const last = held.live[held.live.length - 1];
  // A running text is laid a piece at a time, so a carriage return is folded away here, once, rather than wherever
  // the whole of it is read again.
  const text = String(payload.text || "").replace(/\r\n?/g, "\n");
  switch (payload.kind) {
    case "text":
      if (last && last.type === "text" && last.open) last.text += text;
      else held.live.push({ type: "text", text, open: true });
      break;
    case "thinking":
      if (last && last.type === "thinking" && last.open) last.text += text;
      else held.live.push({ type: "thinking", text, open: true });
      break;
    // A block ended. It draws nothing of its own: the pieces either side are already separate rows, so all it says is
    // that the words after it open a block of their own.
    case "boundary":
      if (last) last.open = false;
      break;
    case "wake":
      held.live.push({ type: "wake", text });
      break;
    case "arguments": {
      const at = byCall(held, payload.call_id);
      if (at) {
        at.args = (at.args || "") + text;
        at.rev += 1;
      }
      break;
    }
    case "tool_start": {
      let args = payload.args || "";
      try {
        args = JSON.stringify(JSON.parse(args), null, 2);
      } catch {
        // A half-said argument list is shown as it arrived.
      }
      const item = {
        type: "tool",
        call_id: payload.call_id,
        name: payload.name || "",
        args,
        intent: payload.intent || "",
        status: "running",
        note: "",
        rev: 1,
      };
      held.live.push(item);
      calls.set(held.id + ":" + payload.call_id, item);
      break;
    }
    case "tool_progress": {
      const at = byCall(held, payload.call_id);
      if (at) {
        // A progress piece is an increment, and the head has one row: what the call printed last is what stands there.
        at.note = newest(at.note + text);
        at.rev += 1;
      }
      break;
    }
    case "tool_end": {
      const at = byCall(held, payload.call_id);
      const items = Array.isArray(payload.ok) ? payload.ok : [];
      const failed = items.some((item) => item && item.ok === false);
      if (at) {
        at.status = failed ? "failed" : "done";
        at.result = payload.result || "";
        at.memo = payload.memo || null;
        at.took = payload.duration_ms || 0;
        at.note = "";
        at.ok = items;
        at.rev += 1;
      }
      break;
    }
    default:
      break;
  }
  return started;
}

// The one live call this id names: a round says hundreds of argument pieces, so the lookup is kept, not walked. A
// call belongs to the conversation that said it, and two conversations may name their calls alike.
const calls = new Map();

function byCall(held, id) {
  return calls.get(held.id + ":" + id) || null;
}

// The last line of what a call has printed so far: a running shell hands its output over as increments, and the head
// carries one row of it.
function newest(said) {
  const rows = String(said).replace(/\r\n?/g, "\n").split("\n");
  for (let i = rows.length - 1; i >= 0; i -= 1) {
    if (rows[i].trim()) return rows[i].trim();
  }
  return "";
}

// One batch of a running round landed: hand the live node over as provisional so landed blocks render with rewind right away.
function handover(held, payload) {
  held.live = [];
  const node = held.liveNode;
  held.liveNode = null;
  calls.clear();
  const round = {
    turn: payload.turn,
    ranges: payload.ranges || [],
    compact: !!payload.compact,
  };
  const existing = held.view.get(round.turn);
  if (existing) {
    if (node) existing.append(...node.childNodes);
    existing.dataset.provisional = "1";
  } else if (node) {
    node.classList.remove("live");
    node.dataset.provisional = "1";
    held.view.set(round.turn, node);
  }
  const at = held.structure.findIndex((one) => one.turn === round.turn);
  if (at >= 0) held.structure[at] = round;
  else held.structure.push(round);
  return round;
}

// One lap of a running round landed: its rows are storage's now, so hand over the live pieces and fetch the missing blocks.
function stored(held, payload) {
  if (dropShortNotices(held)) announce("tail");
  const ranges = payload.ranges || [];
  if (!ranges.length) return;
  handover(held, payload);
  const missing = ranges.filter((r) => !loaded(held, { ranges: [r] }));
  if (missing.length) blocks(held.id, missing);
}

// The round closed: its rows come from storage now, so the live pieces go and the ranges are asked for.
function closed(held, payload) {
  const comp = held.compacting;
  held.busy = false;
  held.liveTurn = null;
  held.compacting = null;
  const round = handover(held, payload);
  // A compaction keeps the figures this page measured: the context before, and the estimate it leaves once billed.
  if (payload.compact) {
    const mark = { before: comp && comp.turn === payload.turn ? comp.before : null, after: null };
    held.marks.set(payload.turn, mark);
    bill(held.id).then(() => {
      if (held.usage && held.usage.context) {
        mark.after = held.usage.context;
        held.view.delete(payload.turn);
        if (state.active === held.id) announce("sheet");
      }
    });
  }
  blocks(held.id, round.ranges);
}
