// Every frame the bridge pushes, folded directly onto the session's single turn axis: live pieces append to the active
// round on `held.structure`, and landed ranges settle in place without rebuilding the DOM.

import { bill, blocks, open, reason, refresh } from "../../core/api.js";
import { announce, state } from "../../core/store.js";
import { takeHead, yieldQueue } from "../composer/talk.js";
import { enter } from "./list.js";
import { loaded } from "./window.js";

function nextTurn(held) {
  const last = held.structure[held.structure.length - 1];
  return last ? last.turn + 1 : 1;
}

// Update a round's turn number and keep `held.mounted` and `data-turn` in sync.
function rekeyTurn(held, round, turn) {
  if (round.turn === turn) return;
  const node = held.mounted.get(round.turn);
  if (node) {
    held.mounted.delete(round.turn);
    node.dataset.turn = String(turn);
    held.mounted.set(turn, node);
  }
  round.turn = turn;
}

// Find or create the streaming round on the single axis for `turn` (or the active tail when `turn` is not yet known).
export function activeRound(held, turn = null, create = true) {
  const list = held.structure;
  let round = null;
  if (turn != null) {
    for (let i = list.length - 1; i >= 0; i -= 1) {
      if (list[i].turn === turn) {
        round = list[i];
        break;
      }
    }
    if (!round) {
      const last = list[list.length - 1];
      if (last && last.streaming && (!last.ranges || !last.ranges.length)) {
        rekeyTurn(held, last, turn);
        round = last;
      }
    }
  } else {
    const last = list[list.length - 1];
    if (last && last.streaming) round = last;
  }
  if (!round && create) {
    round = {
      turn: turn != null ? turn : nextTurn(held),
      ranges: [],
      compact: Boolean(held.compacting && turn != null && held.compacting.turn === turn),
      streaming: true,
      items: [],
      height: null,
      seenAt: Date.now(),
    };
    list.push(round);
  }
  if (round && create) {
    if (!round.items) round.items = [];
    if (held.compacting && held.compacting.turn === round.turn) round.compact = true;
  }
  return round;
}

// Optimistically append the user's own line onto the tail round when sending a message.
export function pushUser(held, text) {
  const round = activeRound(held, null, true);
  round.streaming = true;
  const item = { type: "user", text };
  round.items.push(item);
  return item;
}

// Bind the server-assigned turn number from `subscribe/submit` onto the optimistic tail round.
export function bindTurn(held, item, turn) {
  if (turn == null) return;
  for (let i = held.structure.length - 1; i >= 0; i -= 1) {
    const round = held.structure[i];
    if (round.items && round.items.includes(item)) {
      rekeyTurn(held, round, turn);
      return;
    }
  }
}

// Roll back an optimistic user line when `subscribe/submit` fails.
export function dropUser(held, item) {
  const last = held.structure[held.structure.length - 1];
  if (!last || !last.items) return;
  last.items = last.items.filter((one) => one !== item);
  if (!last.items.length && (!last.ranges || !last.ranges.length)) {
    held.structure.pop();
    const node = held.mounted.get(last.turn);
    if (node) {
      node.remove();
      held.mounted.delete(last.turn);
    }
  }
}

// Drop any in-flight streaming state when entering or reconnecting a session.
export function resetStream(held) {
  const list = held.structure;
  while (list.length && list[list.length - 1].streaming) {
    const last = list[list.length - 1];
    if (!last.ranges || !last.ranges.length) list.pop();
    else {
      last.streaming = false;
      last.items = null;
      break;
    }
  }
  held.busy = false;
  held.compacting = null;
  held.audits = [];
  forget();
}

function dropShortNotices(round) {
  if (!round || !round.items || !round.items.length) return false;
  const before = round.items.length;
  round.items = round.items.filter((one) => one.type !== "notice");
  return round.items.length !== before;
}

function appendUniqueUser(round, text) {
  const last = round.items[round.items.length - 1];
  if (!(last && last.type === "user" && last.text === text)) {
    round.items.push({ type: "user", text });
  }
}

export function absorb(held, frame) {
  if (frame.kind !== "stream") return;
  const payload = frame.payload || {};
  if (payload.session != null && payload.session !== held.id) return;
  const turn = payload.turn != null ? payload.turn : null;

  if (frame.name === "notice") {
    const level = (payload.text && payload.text.kind) || "notice";
    const text = reason(payload.text);
    if (level === "error") {
      held.notices.push({ text });
      announce("sheet");
    } else {
      const round = activeRound(held, turn, true);
      round.streaming = true;
      dropShortNotices(round);
      round.items.push({ type: "notice", level, text });
      announce("tail");
    }
    return;
  }

  if (frame.name === "signal") {
    if (payload.signal === "rewind") {
      if (payload.session != null && payload.session !== held.id) enter(payload.session);
      else open(held.id);
    } else if (payload.signal === "name") {
      refresh();
    } else if (payload.signal === "model" || payload.signal === "cwd") {
      open(held.id).then(() => {
        if (state.active === held.id) announce("capsule");
      });
    } else if (payload.signal === "compact") {
      held.compacting = { turn: payload.turn, before: null, after: null };
      const round = activeRound(held, payload.turn, true);
      round.compact = true;
      round.streaming = true;
      announce();
      bill(held.id).then(() => {
        const live = held.compacting;
        if (live && live.turn === payload.turn && held.usage) live.before = held.usage.context;
      });
    } else if (payload.signal === "user" || payload.signal === "mailbox") {
      const round = activeRound(held, turn, true);
      round.streaming = true;
      dropShortNotices(round);
      if (payload.text) {
        yieldQueue(held);
        appendUniqueUser(round, String(payload.text));
        announce();
      } else {
        const opened = takeHead(held);
        if (opened) {
          appendUniqueUser(round, opened);
          announce();
        }
      }
    } else if (payload.signal === "audit") {
      const id = payload.id;
      if (id && !held.audits.some((item) => item.id === id)) {
        held.audits.push({
          id: String(id),
          tool: String(payload.tool || "shell"),
          reasons: String(payload.reasons || ""),
          detail: String(payload.detail || ""),
          patterns: Array.isArray(payload.patterns) ? payload.patterns.map(String) : [],
          spans: payload.spans || null,
        });
        if (state.active === held.id) announce("audit");
      }
    } else if (payload.signal === "audit_done") {
      const id = payload.id;
      if (id) {
        const before = held.audits.length;
        held.audits = held.audits.filter((item) => item.id !== id);
        if (held.audits.length !== before && state.active === held.id) announce("audit");
      }
    }
    return;
  }

  if (payload.usage && payload.usage.prompt > 0) bill(held.id);

  if (payload.ranges) {
    if (payload.closed !== false) {
      closed(held, payload);
      state.streaming = false;
    } else {
      stored(held, payload);
    }
    announce();
    return;
  }

  if (frame.name === "compact") {
    const current = held.compacting;
    if (!current || current.turn !== turn) {
      held.compacting = { turn, before: null, after: null };
      const round = activeRound(held, turn, true);
      round.compact = true;
    }
  }
  announce(piece(held, payload, turn) ? "all" : "tail");
}

export function forget() {
  calls.clear();
}

function piece(held, payload, turn) {
  const round = activeRound(held, turn, true);
  round.streaming = true;
  dropShortNotices(round);
  const started = !held.busy;
  held.busy = true;
  if (started) held.rewound = null;
  state.streaming = true;

  const items = round.items;
  const last = items[items.length - 1];
  const text = String(payload.text || "").replace(/\r\n?/g, "\n");
  switch (payload.kind) {
    case "text":
      if (last && last.type === "text" && last.open) last.text += text;
      else items.push({ type: "text", text, open: true });
      break;
    case "thinking":
      if (last && last.type === "thinking" && last.open) last.text += text;
      else items.push({ type: "thinking", text, open: true });
      break;
    case "boundary":
      if (last) last.open = false;
      break;
    case "wake":
      items.push({ type: "wake", text });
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
      } catch {}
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
      items.push(item);
      calls.set(held.id + ":" + payload.call_id, item);
      break;
    }
    case "tool_progress": {
      const at = byCall(held, payload.call_id);
      if (at) {
        at.note = newest(at.note + text);
        at.rev += 1;
      }
      break;
    }
    case "tool_end": {
      const at = byCall(held, payload.call_id);
      const ok = Array.isArray(payload.ok) ? payload.ok : [];
      if (at) {
        at.status = ok.some((item) => item && item.ok === false) ? "failed" : "done";
        at.result = payload.result || "";
        at.memo = payload.memo || null;
        at.took = payload.duration_ms || 0;
        at.note = "";
        at.ok = ok;
        at.rev += 1;
      }
      break;
    }
    default:
      break;
  }
  return started;
}

const calls = new Map();
const byCall = (held, id) => calls.get(held.id + ":" + id) || null;

function newest(said) {
  const rows = String(said).replace(/\r\n?/g, "\n").split("\n");
  for (let i = rows.length - 1; i >= 0; i -= 1) {
    if (rows[i].trim()) return rows[i].trim();
  }
  return "";
}

// Keep the active branch's entry inside `held.branches` in sync with newly landed ranges so fork switchers appear immediately.
function syncBranchStructure(held) {
  if (!Array.isArray(held.branches) || held.branches.length <= 1) return;
  const latest = held.structure
    .filter((r) => r.ranges && r.ranges.length)
    .map((r) => ({ turn: r.turn, ranges: r.ranges }));
  held.branches = held.branches.map((b) => (b.id === held.id ? { ...b, structure: latest } : b));
}

function stored(held, payload) {
  const round = activeRound(held, payload.turn, true);
  if (dropShortNotices(round)) announce("tail");
  const ranges = payload.ranges || [];
  if (!ranges.length) return;
  round.ranges = ranges;
  round.compact = !!payload.compact;
  syncBranchStructure(held);
  const missing = ranges.filter((r) => !loaded(held, { ranges: [r] }));
  if (missing.length) blocks(held.id, missing);
}

function closed(held, payload) {
  const comp = held.compacting;
  held.busy = false;
  held.compacting = null;
  calls.clear();
  const round = activeRound(held, payload.turn, true);
  round.streaming = false;
  round.ranges = payload.ranges || [];
  round.compact = !!payload.compact;
  syncBranchStructure(held);
  if (payload.compact) {
    const mark = { before: comp && comp.turn === payload.turn ? comp.before : null, after: null };
    held.marks.set(payload.turn, mark);
    bill(held.id).then(() => {
      if (held.usage && held.usage.context) {
        mark.after = held.usage.context;
        const node = held.mounted.get(payload.turn);
        if (node) {
          node.remove();
          held.mounted.delete(payload.turn);
        }
        if (state.active === held.id) announce("sheet");
      }
    });
  }
  blocks(held.id, round.ranges);
}
