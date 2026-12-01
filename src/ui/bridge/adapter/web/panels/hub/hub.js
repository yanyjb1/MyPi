// The hub drawer: the conversations one session spawned, the one standing open under it, and the blocks that one wrote. It reads the list on every draw and keeps its own copy of each spawned conversation's history, so a drawer can watch conversations the transcript is not standing in.
import { build, clear, fetchTemplate, text } from "../../js/core/template.js";
import { bodies, children, shape } from "../../js/core/api.js";
import { refresh as refreshPanel } from "../../js/components/panels.js";
import { enter } from "../../js/components/chat/list.js";
import { resultText, short } from "../../js/core/format.js";
import { noteOf, parsed } from "../../js/render/tools.js";

const HERE = "/panels/hub/";

// How many lines an open card keeps in hand, newest last.
const SPAN = 60;

// How long a running conversation's blocks stand before they are read again: a drawer that redraws ten times a second does not ask ten times.
const FRESH = 2000;
// What this drawer knows: the list as it last arrived, the conversation standing open, and what each spawned one has said.
// The last is the drawer's own reading, kept here rather than in the page's memory: a conversation nobody is standing in is nobody's page.
const held = {
  session: null,
  rows: [],
  loaded: false,
  open: null,
  said: new Map(),
};

// When each spawned conversation was last read, and the reads still on their way: one question per conversation, however often the drawer draws.
const asked = new Map();
const flying = new Set();

// The one whole line a finger has tapped up, and the node it stands in.
let openKey = null;
let openNode = null;

// What a spawned conversation is called: its name, else its first word, else its id.
function title(row) {
  if (row.name) return row.name;
  if (row.first_user) return short(row.first_user, 60);
  return "subagent #" + row.id;
}

// One line's worth of words: every run of space and every break folded to one space, the way a one-line stream shows prose.
function oneLine(said) {
  return String(said ?? "")
    .replace(/\s+/g, " ")
    .trim();
}

// Every block one conversation wrote as one line each, oldest first: a tool call and its result are one line, because a call that ran is one thing that happened.
function lines(found) {
  const calls = new Map();
  const out = [];
  for (const block of found) {
    if (block.kind === "tool_request") {
      const raw = String(block.intent || noteOf(block.name, parsed(block.args), ""));
      const line = {
        at: block.id,
        role: block.name || "tool",
        said: oneLine(raw),
        full: raw.trim(),
        status: "running",
      };
      if (block.call_id) calls.set(block.call_id, line);
      out.push(line);
      continue;
    }
    if (block.kind === "tool_result") {
      const items = Array.isArray(block.ok) ? block.ok : [];
      const lost = items.some((item) => item && item.ok === false);
      const line = block.call_id ? calls.get(block.call_id) : null;
      if (line) {
        line.status = lost ? "error" : "ok";
        if (!line.said) {
          const raw = resultText(block.result);
          line.said = oneLine(raw);
          line.full = raw.trim();
        }
      } else {
        const raw = resultText(block.result);
        out.push({
          at: block.id,
          role: block.name || "tool",
          said: oneLine(raw),
          full: raw.trim(),
          status: lost ? "error" : "ok",
        });
      }
      continue;
    }
    if (block.kind === "todo") continue;
    const raw = String(block.content || block.text || "");
    out.push({ at: block.id, role: block.kind || "block", said: oneLine(raw), full: raw.trim(), status: "ok" });
  }
  return out;
}

// The conversations this one spawned: a running one leads, a finished one follows.
async function reload(session) {
  if (!session) {
    held.rows = [];
    held.loaded = true;
    return;
  }
  try {
    const answer = await children({ session });
    held.rows = answer.rows || [];
  } catch {
    held.rows = [];
  }
  held.loaded = true;
}

// Every block a spawned conversation has said, in the order its rounds hold them; nothing for one not yet read.
function known(id) {
  const kept = held.said.get(id);
  if (!kept || !kept.structure.length) return null;
  // A borrowed round holds ranges another round already owns: a block stands once, where its own round put it.
  const seen = new Set();
  const found = [];
  for (const round of kept.structure) {
    for (const [lo, hi] of round.ranges || []) {
      for (let at = lo; at <= hi; at += 1) {
        const block = kept.blocks.get(at);
        if (block && !seen.has(at)) {
          seen.add(at);
          found.push(block);
        }
      }
    }
  }
  return found;
}

// One conversation's lines, worked out once per read: the drawer is filled on every repaint, and folding every body again there is a walk of the whole history each time.
function talk(id) {
  const kept = held.said.get(id);
  if (!kept) return { lines: [], count: 0 };
  if (!kept.talk) {
    const found = known(id) || [];
    kept.talk = { lines: lines(found), count: found.length };
  }
  return kept.talk;
}

// One spawned conversation's history, read through the two doors the transcript reads with but into this drawer's own cache: `init` for the shape, `blocks` for the ranges its own rounds name. Never a span across rounds, since a span reaches blocks other conversations own and the door refuses it.
async function read(row) {
  if (!row || flying.has(row.id)) return;
  const now = Date.now();
  if (known(row.id) && !row.running) return;
  if (now - (asked.get(row.id) || 0) < FRESH) return;
  flying.add(row.id);
  asked.set(row.id, now);
  try {
    const snapshot = await shape(row.id);
    const kept = { structure: snapshot.structure || [], blocks: new Map() };
    for (const block of snapshot.blocks || []) kept.blocks.set(block.id, block);
    const ranges = kept.structure.flatMap((round) => round.ranges || []);
    if (ranges.length) {
      const answer = await bodies(row.id, ranges);
      for (const block of answer.blocks || []) kept.blocks.set(block.id, block);
    }
    held.said.set(row.id, kept);
  } catch {
    // A conversation the door would not read keeps whatever was already here.
  } finally {
    flying.delete(row.id);
    // The reader's drawer says what just landed; nothing else on the page moved.
    refreshPanel("hub");
  }
}

// A card the reader opened is read at once, however long it last stood unread.
function readNow(row) {
  if (!row) return;
  asked.delete(row.id);
  read(row);
}

// Whether this screen has a finger and no pointer to hover with.
function coarse() {
  return matchMedia("(hover: none), (pointer: coarse)").matches;
}

// One line, whole or cut: a pointer reads the whole of it from the line's own title, a finger taps it up.
function putLine(stream, row, item) {
  const line = build("tpl-hub-line");
  line.querySelector(".dot").dataset.status = item.status;
  text(line, "role", item.role);
  text(line, "said", item.said);
  line.title = item.role + " · " + item.full;
  stream.append(line);
  const whole = document.createElement("div");
  const key = row.id + ":" + item.at;
  whole.className = "whole";
  whole.textContent = item.full || item.said;
  whole.hidden = openKey !== key;
  line.dataset.open = whole.hidden ? "0" : "1";
  if (!whole.hidden) openNode = whole;
  line.addEventListener("click", () => {
    if (!coarse()) return;
    const up = whole.hidden;
    if (openNode && openNode !== whole) {
      openNode.hidden = true;
      openNode.previousElementSibling.dataset.open = "0";
    }
    whole.hidden = !up;
    line.dataset.open = up ? "1" : "0";
    openNode = up ? whole : null;
    openKey = up ? key : null;
  });
  stream.append(whole);
}

// One card: its head always, and its stream of lines while it stands open.
function card(row, box) {
  const node = build("tpl-hub-card");
  const open = held.open === row.id;
  node.dataset.status = row.running ? "running" : "done";
  node.dataset.open = open ? "1" : "0";
  node.dataset.id = String(row.id);
  const head = node.querySelector(".head");
  head.querySelector(".dot").dataset.status = row.running ? "running" : "idle";
  text(head, "name", title(row));
  const spoken = talk(row.id);
  const said = spoken.lines;
  const latest = said[said.length - 1];
  text(head, "preview", latest ? latest.role + " · " + latest.said : "not read yet");
  text(head, "tag", row.running ? "running" : "done");
  head.addEventListener("click", () => {
    held.open = open ? null : row.id;
    if (held.open) readNow(row);
    fill(box);
  });
  if (!open) return node;

  const body = node.querySelector(".drawer");
  body.hidden = false;
  const stream = body.querySelector(".stream");
  if (!said.length) {
    const empty = document.createElement("div");
    empty.className = "empty";
    empty.textContent = flying.has(row.id) ? "reading this subagent…" : "nothing read yet";
    stream.append(empty);
  } else {
    for (const item of said.slice(-SPAN)) putLine(stream, row, item);
  }
  const foot = body.querySelector(".foot");
  text(foot, "count", spoken.count ? said.length + " events" : "");
  const jump = foot.querySelector(".jump");
  jump.textContent = "Open full session";
  jump.addEventListener("click", () => enter(row.id, { id: held.session }));
  return node;
}

function fill(box) {
  openNode = null;
  const running = held.rows.filter((row) => row.running).length;
  const dot = box.querySelector(".hub-summary .dot");
  if (dot) dot.dataset.status = running ? "running" : "idle";
  const count = box.querySelector(".hub-summary .said");
  if (count) count.textContent = `${running} running · ${held.rows.length} total`;
  const list = box.querySelector(".hub-list");
  clear(list);
  if (!held.rows.length) {
    const empty = document.createElement("div");
    empty.className = "empty";
    empty.textContent = held.loaded ? "no subagents in this session" : "reading…";
    list.append(empty);
    return;
  }
  const sorted = [...held.rows].sort((a, b) => Number(b.running) - Number(a.running));
  for (const row of sorted) list.append(card(row, box));
}

export function register(PanelRegistry) {
  PanelRegistry.register({
    id: "hub",
    label: "hub",
    css: HERE + "hub.css",
    template: () => fetchTemplate(HERE + "hub.html"),
    async load(session) {
      held.session = session ? session.id : null;
      held.open = null;
      await reload(held.session);
      const running = held.rows.find((row) => row.running);
      if (running) readNow(running);
    },
    async fill(box, session) {
      const id = session ? session.id : null;
      if (id !== held.session) {
        held.session = id;
        held.open = null;
        await reload(id);
      }
      fill(box);
      // The read lands in the drawer's own cache and asks the drawer alone to say it again.
      read(held.rows.find((row) => row.id === held.open) || held.rows.find((row) => row.running));
    },
  });
}
