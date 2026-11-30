// Entering a conversation and starting one: the stream first, then the rows, so no frame lands before its shape. A draft is nothing the server knows about until its first word, which is why it is made here too.

import { bill, create, follow, keepAlive, letGo, open, windowed } from "../../core/api.js";
import { at, clear } from "../../core/template.js";
import { announce, dropPanel, ensure, keep, slot, state } from "../../core/store.js";
import { send } from "../composer/talk.js";
import { absorb, forget } from "./stream.js";

export async function enter(id, from = null) {
  if (!id) return null;
  await hold(from);
  if (state.follow) state.follow.close();
  if (state.active !== id) dropPanel();
  const held = ensure(id);
  state.active = id;
  state.refusal = null;
  state.session = held;
  state.pinned = true;
  held.under = from ? from.id : null;
  reset(held);
  keep(id);
  announce();
  state.follow = follow(id, {
    frame: (frame) => absorb(held, frame),
    again: () => reset(held),
  });
  state.streaming = true;
  await open(id);
  state.streaming = false;
  // A conversation the server no longer has is no conversation: the tab forgets it and takes a draft instead.
  if (!held.meta) {
    // Nothing follows a conversation the server does not have: its stream is let go with it.
    if (state.follow) state.follow.close();
    state.follow = null;
    state.active = null;
    state.session = null;
    keep(null);
    return null;
  }
  await Promise.all([bill(id), windowed()]);
  return id;
}

// A spawned conversation is read with the one that spawned it booked, because the page follows one conversation at a time and a conversation nobody holds is let go with its workers. Going back hands that one back.
async function hold(from) {
  const wanted = from ? from.id : null;
  if (state.kept === wanted) return;
  const was = state.kept;
  state.kept = wanted;
  if (was) await letGo(was);
  if (wanted) await keepAlive(wanted);
}

// The round a conversation was saying, dropped whole: the socket replays it from its first frame, so every piece laid here before belongs to a copy that is about to be written again.
function reset(held) {
  held.live = [];
  held.liveNode = null;
  held.busy = false;
  held.liveTurn = null;
  forget();
}

// Opening a draft writes nothing: the rail keeps its rows and the server keeps its count.
export function fresh() {
  if (state.follow) state.follow.close();
  dropPanel();
  state.follow = null;
  state.active = null;
  state.session = null;
  keep(null);
  // The new draft keeps the directory and the model the last one stood on: only the effort starts over.
  const held = slot();
  state.draft = { cwd: held.cwd, model: held.model, effort: "auto" };
  announce();
}

export function isDraft() {
  return !state.session;
}

// A draft's first message makes the session it needs, then says what was typed.
export async function speak(line) {
  const held = slot();
  const session = await create(held.cwd, held.model, held.effort);
  if (session) await enter(session);
  await send(line);
}

// The head of the middle column: which conversation is on screen, and whether it is still answering.
export function head() {
  const held = state.session;
  const main = at("main");
  main.dataset.empty = held ? "0" : "1";
  at("topbar").querySelector("h1").textContent = held ? (held.meta && held.meta.name) || `session ${held.id}` : "mypi";
  const acts = clear(at("session-acts"));
  if (!held || !held.busy) return;
  const running = document.createElement("span");
  running.className = "meta";
  running.textContent = "running";
  acts.append(running);
}

// The one act the notice carries: back to the conversation this one was spawned from, with its own stream let go and that one's taken up again.
export function back() {
  const held = state.session;
  if (!held || !held.under) return;
  const row = state.rows.find((one) => one.id === held.under);
  if (row) enter(row.id);
}
