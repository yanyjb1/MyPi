// The left column: the session list with the conversations each row spawned under it, the one act it offers — a draft — and the two writes each row carries, both asked for in a native modal so neither is a slip.

import { at, build, clear, text } from "../core/template.js";
import { state } from "../core/store.js";
import { children, hostList, keepAlive, letGo, refresh, remove, rename } from "../core/api.js";
import { enter, fresh } from "./chat/list.js";
import { short } from "../core/format.js";

const roomy = matchMedia("(min-width: 71rem)");
const coarse = matchMedia("(pointer: coarse)");

function closeIfNarrow() {
  if (!roomy.matches) document.body.dataset.rail = "closed";
}

function title(row) {
  if (row.name) return row.name;
  if (row.first_user) return short(row.first_user, 80);
  return "session " + row.id;
}

// A modal that answers with its own field's text, or with `true` when it only had to be confirmed: the field is part of the template, so a prompt and a yes-or-no are the same dialog with one row hidden.
function ask(word, label, danger, value) {
  return new Promise((done) => {
    const modal = build("tpl-dialog");
    text(modal, "text", word);
    const yes = modal.querySelector('[data-ref="yes"]');
    yes.textContent = label;
    if (danger) yes.className = "btn danger";
    const box = modal.querySelector('[data-ref="field"]');
    const asked = typeof value === "string";
    if (asked) {
      box.hidden = false;
      box.value = value;
    }
    const answer = () => {
      const said = asked ? box.value.trim() : true;
      modal.close();
      done(asked ? said || null : true);
    };
    yes.addEventListener("click", answer);
    if (asked) {
      box.addEventListener("keydown", (event) => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        answer();
      });
    }
    modal.querySelector('[data-ref="no"]').addEventListener("click", () => modal.close());
    modal.addEventListener("close", () => {
      modal.remove();
      done(asked ? null : false);
    });
    document.body.append(modal);
    modal.showModal();
    if (asked) {
      box.focus();
      box.select();
    }
  });
}

function confirm(word, label, danger = true) {
  return ask(word, label, danger, null);
}

// One line of text, held as the modal's own field: an empty answer is no answer.
function typed(word, label, value = "") {
  return ask(word, label, false, value);
}

// What a spawned conversation is called: its name, else its first word, else its id.
function spawnedTitle(row) {
  if (row.name) return row.name;
  if (row.first_user) return short(row.first_user, 60);
  return "subagent #" + row.id;
}

// The questions already on their way, so a burst of draws asks once.
const flying = new Set();

// The conversations one row spawned: a question naming a session books that session while the answer travels, so only one is in the air at a time, and the answer is kept where the list is drawn from.
async function kids(id) {
  if (flying.has(id)) return;
  flying.add(id);
  try {
    const answer = await children({ session: id });
    state.spawned.set(id, answer.rows || []);
  } catch {
    state.spawned.set(id, []);
  } finally {
    flying.delete(id);
  }
}

// The conversation on screen is the one whose spawned conversations are asked again on every draw; a row that is not being read keeps what it last answered.
export async function load() {
  const held = state.session;
  if (!held) return;
  const before = JSON.stringify(state.spawned.get(held.id) || []);
  await kids(held.id);
  if (JSON.stringify(state.spawned.get(held.id) || []) !== before) draw();
}

// Whether this row is the conversation being read, another branch in its tree, or one it spawned.
function inside(row) {
  const held = state.session;
  if (!held) return false;
  if (held.id === row.id || held.id === row.active_session) return true;
  if ((held.branches || []).some((b) => b.id === row.id)) return true;
  return (state.spawned.get(row.id) || []).some((kid) => kid.id === held.id);
}

// One conversation a row spawned, as one line of the tree.
function spawnedRow(from, row) {
  const node = document.createElement("button");
  node.type = "button";
  node.className = "sub";
  node.dataset.on = state.session && state.session.id === row.id ? "1" : "0";
  const dot = document.createElement("span");
  dot.className = "dot";
  dot.dataset.on = row.running ? "1" : "0";
  const name = document.createElement("span");
  name.className = "name";
  name.textContent = spawnedTitle(row);
  const said = document.createElement("span");
  said.className = "state";
  said.textContent = row.running ? "run" : "done";
  node.append(dot, name, said);
  node.addEventListener("click", () => {
    closeIfNarrow();
    enter(row.id, { id: from.id });
  });
  return node;
}

export function draw() {
  const list = clear(at("session-list"));
  if (!state.rows.length) {
    const empty = document.createElement("li");
    empty.className = "empty";
    empty.textContent = "no sessions yet";
    list.append(empty);
    return;
  }
  for (const row of state.rows) {
    const running = state.session && state.session.id === row.id && state.session.busy;
    const node = build("tpl-rail-item");
    node.classList.add("row");
    node.dataset.on = inside(row) ? "1" : "0";
    node.dataset.live = running ? "1" : "0";
    node.addEventListener("click", () => {
      closeIfNarrow();
      enter(row.active_session ?? row.id);
    });
    text(node, "title", title(row));
    text(node, "id", "#" + row.id);
    const roundsLabel = row.rounds ? row.rounds + "r" : "";
    const branchLabel = row.branches > 1 ? row.branches + "b" : "";
    text(node, "rounds", [roundsLabel, branchLabel].filter(Boolean).join(" · "));
    text(node, "time", row.last_ts ? short(String(row.last_ts).replace("T", " "), 16) : "");
    text(node, "live", running ? "running" : "");

    // The pin hosts this session to keep it alive with nobody watching it, and takes it back the same way.
    const hosted = state.hosted.has(row.id);
    const hot = state.hosted.get(row.id);
    node.dataset.hosted = hosted ? "1" : "0";
    if (hosted) node.dataset.hostState = hot ? "running" : "idle";
    text(node, "hostTag", hosted ? (hot ? "· running" : "· hosted") : "");
    const pin = node.querySelector(".host-pin");
    pin.title = hosted ? "stop hosting this session" : "host this session";
    pin.addEventListener("click", async (event) => {
      event.stopPropagation();
      if (hosted) {
        state.hosted.delete(row.id);
        draw();
        await letGo(row.id);
      } else {
        state.hosted.set(row.id, false);
        draw();
        await keepAlive(row.id);
      }
    });

    // The fold stands only on a row with something to open, and a row with nothing keeps the same box as a blank so every title starts on one line.
    const known = state.spawned.get(row.id);
    const branch = known || [];
    const open = state.expanded.has(row.id);
    const fold = node.querySelector(".tri");
    fold.hidden = !branch.length;
    fold.setAttribute("aria-expanded", open ? "true" : "false");
    fold.addEventListener("click", async (event) => {
      event.stopPropagation();
      if (open) {
        state.expanded.delete(row.id);
        draw();
        return;
      }
      state.expanded.add(row.id);
      await kids(row.id);
      draw();
    });

    node.querySelector(".rename").addEventListener("click", async (event) => {
      event.stopPropagation();
      const said = await typed("name this session", "rename", row.name || "");
      if (said) rename(said, row.id);
    });
    node.querySelector(".remove").addEventListener("click", async (event) => {
      event.stopPropagation();
      const sure = await confirm("delete session #" + row.id + " for good?", "delete");
      if (sure) remove(row.id);
    });
    list.append(node);

    if (!open || !branch.length) continue;
    const item = document.createElement("li");
    item.className = "branch";
    const tree = document.createElement("ul");
    tree.className = "subs";
    const sorted = [...branch].sort((a, b) => Number(b.running) - Number(a.running));
    for (const kid of sorted) tree.append(spawnedRow(row, kid));
    item.append(tree);
    list.append(item);
  }
}

function start() {
  closeIfNarrow();
  fresh();
  if (!coarse.matches) at("say").focus();
}

export function wire() {
  at("new-session").addEventListener("click", start);
  // The list goes stale quietly, so it is asked again while the tab is in front, the spawned conversations with it.
  setInterval(() => {
    if (document.visibilityState !== "visible") return;
    refresh().then(load);
  }, 15_000);
  // The kept sessions' lamps: a light poll of the door's own list, only while the tab is in front and something is hosted.
  setInterval(async () => {
    if (document.visibilityState !== "visible" || !state.hosted.size) return;
    try {
      const answer = await hostList();
      let changed = false;
      for (const { session, turn } of answer.sessions || []) {
        if (!state.hosted.has(session)) continue;
        const running = turn != null;
        if (state.hosted.get(session) !== running) {
          state.hosted.set(session, running);
          changed = true;
        }
      }
      if (changed) draw();
    } catch {
      // A poll that missed changes no lamp: the next one asks again.
    }
  }, 3000);
}
