// The door: the socket every question goes through, and one of its own for each conversation the page follows, so every answer and every frame lands in the store as the page's own state.

import { address, announce, ensure, failed, keep, slot, state } from "./store.js";

// The name the page answers to; a browser may not set a head on a socket, so the name is said as its sub-protocol.
const ADAPTER = "webui";

// The ladder a broken socket is dialled again on, how long a dial waits for the handshake, and how long a question waits for its answer before the door is called silent.
const LATER = [500, 1000, 2000, 4000, 8000];
const HANDSHAKE = 5000;
const PATIENCE = 35_000;

// This tab's own name, made once and kept in its own storage: each socket carries it so the bridge treats every tab as its own front end.
const TAB = tabName();

function tabName() {
  const kept = sessionStorage.getItem("mypi.tab");
  if (kept) return kept;
  const made = (crypto.randomUUID && crypto.randomUUID()) || String(Math.random()).slice(2);
  sessionStorage.setItem("mypi.tab", made);
  return made;
}

// The socket questions go on, the dial in flight, and the turn a question's id is taken from.
let link = null;
let dialing = null;
let seq = 0;
// Questions waiting for an answer, by the id the door echoes back.
const waiting = new Map();

// The server refuses with a keyed text and the door with a code; a stream notice carries that same shape, so this is also how a notice becomes a line.
export function reason(bad) {
  if (!bad) return "refused";
  if (bad.text) return bad.text;
  if (bad.key) {
    const args = bad.args && Object.keys(bad.args).length ? " " + JSON.stringify(bad.args) : "";
    return bad.key + args;
  }
  return bad.message || bad.code || "refused";
}

class Refused extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

// One frame, one answer: the payload the server wrote, or the refusal as it came.
async function ask(kind, name, payload = {}) {
  const ws = await reach();
  const id = ++seq;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      waiting.delete(id);
      reject(new Refused("silent", `no answer to ${kind}/${name}`));
    }, PATIENCE);
    waiting.set(id, { resolve, reject, timer });
    try {
      ws.send(JSON.stringify({ id, kind, name, payload }));
    } catch (e) {
      waiting.delete(id);
      clearTimeout(timer);
      reject(new Refused("unreachable", `the bridge is not answering: ${e.message}`));
    }
  });
}

// The socket questions go on, dialled once however many ask for it at the same moment.
function reach() {
  if (link && link.readyState === WebSocket.OPEN) return Promise.resolve(link);
  if (dialing) return dialing;
  dialing = socket(onAsk).finally(() => {
    dialing = null;
  });
  return dialing;
}

// One socket, its handshake timed, and whoever asked for it taken the moment it opens.
function socket(take) {
  const scheme = location.protocol === "https:" ? "wss:" : "ws:";
  return new Promise((resolve, reject) => {
    let ws;
    try {
      ws = new WebSocket(`${scheme}//${location.host}/?tab=${TAB}`, ADAPTER);
    } catch (e) {
      reject(new Refused("unreachable", `the bridge is not answering: ${e.message}`));
      return;
    }
    let settled = false;
    const giveUp = (said) => {
      if (settled) return;
      settled = true;
      clearTimeout(late);
      reject(new Refused("unreachable", said));
    };
    const late = setTimeout(() => {
      giveUp("the bridge did not answer the socket");
      ws.close();
    }, HANDSHAKE);
    ws.addEventListener("open", () => {
      if (settled) return;
      settled = true;
      clearTimeout(late);
      take(ws);
      resolve(ws);
    });
    ws.addEventListener("error", () => giveUp("the bridge closed the socket"));
    ws.addEventListener("close", () => giveUp("the bridge closed the socket"));
  });
}

// Every frame the question socket says: one carrying an id on the ledger answers that question and nothing else. A reply whose question was given up on carries an id nobody holds.
function onAsk(ws) {
  link = ws;
  ws.addEventListener("message", (event) => {
    let frame;
    try {
      frame = JSON.parse(event.data);
    } catch {
      return;
    }
    if (!frame || typeof frame !== "object") return;
    if (frame.id == null || !waiting.has(frame.id)) return;
    const asked = waiting.get(frame.id);
    waiting.delete(frame.id);
    clearTimeout(asked.timer);
    // The id is the door's own field, so the payload handed on carries none of it.
    delete frame.id;
    if (frame.error) {
      asked.reject(new Refused(frame.error.code || "refused", reason(frame.error)));
    } else {
      asked.resolve(frame);
    }
  });
  ws.addEventListener("close", () => {
    if (link === ws) link = null;
    for (const [id, asked] of waiting) {
      clearTimeout(asked.timer);
      asked.reject(new Refused("unreachable", "the bridge closed the socket"));
      waiting.delete(id);
    }
  });
}

// The socket one followed conversation comes down: a socket carries one conversation, so each gets its own, and nothing but that conversation's own frames is read there.
function onWatch(ws, session, handlers) {
  ws.send(JSON.stringify({ kind: "subscribe", name: "watch", payload: { session } }));
  ws.addEventListener("message", (event) => {
    let frame;
    try {
      frame = JSON.parse(event.data);
    } catch {
      return;
    }
    // The watch's own reply carries the id this socket asked under; it is no frame of the conversation.
    if (!frame || typeof frame !== "object" || frame.id != null) return;
    handlers.frame(frame);
  });
}

// A socket's own end, as a promise a follower waits on before dialling again.
function endedOf(ws) {
  return new Promise((done) => ws.addEventListener("close", () => done(), { once: true }));
}

const call = (name, payload) => ask("call", name, payload);
const post = (name, payload) => ask("post", name, payload);
const subscribe = (name, payload) => ask("subscribe", name, payload);
const local = (name, payload) => ask("local", name, payload);
const hosted = (name, payload) => ask("host", name, payload);

// A conversation kept alive with nobody watching it, and given back when its watcher returns.
export const keepAlive = (session) => hosted("attach", { session });
export const letGo = (session) => hosted("release", { session });

// The door's own list of kept sessions: each `{session, turn}`, the turn being null while the session runs nothing.
export const hostList = () => hosted("list", {});

// The conversations one session spawned, oldest first.
export const children = (payload) => call("children", payload);

// The two writes a message makes and the one read a jump list makes, named for what they say rather than for the door they go through.
export const mailbox = (payload) => post("mailbox", payload);
export const opening = (payload) => subscribe("submit", payload);
export const words = (payload) => call("blocks", payload);

// One conversation's shape, read on its own: the drawer reads conversations the reader is not standing in.
export const shape = (session) => call("init", { session });

// Bodies for ranges of a conversation the reader is not standing in, read without the page's own memory.
export const bodies = (session, ranges) => call("blocks", { session, ranges });

// The notes: one door reads them, the other writes them.
export const memosRead = (ask) => call("memo", ask);
export const memosWrite = (ask) => post("memo", ask);

// One conversation's frames. The door tells a follower everything the running round has said so far the moment it is told to follow, so a broken socket or a reloaded page loses nothing; `again` is what the page clears in exchange, and it runs right after the watch is sent, because that replay may land before the watch's own reply does.
export function follow(session, handlers) {
  let closed = false;
  let rung = 0;
  // The socket this follower stands on, so stopping it shuts the door rather than leaving it talking.
  let live = null;

  const stop = () => {
    closed = true;
    const ws = live;
    live = null;
    if (ws) ws.close();
  };

  const run = async () => {
    while (!closed) {
      let ws = null;
      try {
        ws = await socket((one) => onWatch(one, session, handlers));
        if (closed) {
          ws.close();
          return;
        }
        live = ws;
        rung = 0;
        handlers.again();
        await endedOf(ws);
      } catch {
        if (closed) return;
      }
      live = null;
      if (closed) return;
      const wait = LATER[Math.min(rung, LATER.length - 1)];
      rung += 1;
      await new Promise((done) => setTimeout(done, wait));
    }
  };

  run();
  return { close: stop };
}

// The session list, anchor rows left out: a session's anchor is not a session.
export async function refresh() {
  const before = fingerprint(state.rows);
  let changed = false;
  try {
    const answer = await call("sessions");
    const rows = (answer.rows || []).filter((row) => !row.anchor);
    changed = fingerprint(rows) !== before;
    state.rows = rows;
    if (state.rows.length && !state.active) {
      state.active = state.rows[0].active_session ?? state.rows[0].id;
      changed = true;
    }
  } catch (e) {
    failed(e);
  }
  // A list nobody changed is not a page's worth of redraw: the rail polls this every few seconds.
  if (changed) announce("rail");
}

// What a list of rows says, as one string to compare.
function fingerprint(rows) {
  return JSON.stringify(rows || []);
}

// One conversation's rows: its structure, the blocks it names, and the rungs it runs at.
export async function open(id) {
  const held = ensure(id);
  try {
    const [snapshot, meta] = await Promise.all([call("init", { session: id }), call("meta", { session: id })]);
    held.meta = meta;
    held.structure = snapshot.structure || [];
    held.branches = snapshot.branches || [];
    // The bodies already in hand stay: a conversation entered twice is not read twice.
    for (const block of snapshot.blocks || []) held.blocks.set(block.id, block);
    held.effort = snapshot.effort || "auto";
  } catch (e) {
    failed(e);
  }
  // A reader standing in this conversation gets the page; one who is not gets nothing, since the drawer reads its own.
  if (state.active === id) announce("sheet");
}

// Ranges asked for and not yet answered: two questions about the same blocks are one question.
const pendingRanges = new Set();

// Bodies for the ranges asked for, deduped while a question of the same range is already in flight.
export async function blocks(id, ranges) {
  const held = ensure(id);
  const uncached = (ranges || []).filter(([lo, hi]) => {
    const key = id + ":" + lo + "-" + hi;
    if (pendingRanges.has(key)) return false;
    pendingRanges.add(key);
    return true;
  });

  if (!uncached.length) return;

  try {
    const answer = await call("blocks", { session: id, ranges: uncached });
    for (const block of answer.blocks || []) held.blocks.set(block.id, block);
    // A drawer reading a conversation the reader is not standing in moves nothing of the page.
    if (state.active === id) announce("sheet");
  } catch (e) {
    failed(e);
  } finally {
    for (const [lo, hi] of uncached) {
      pendingRanges.delete(id + ":" + lo + "-" + hi);
    }
  }
}

// A bill asked for while an earlier one is still on its way: the answer in flight settles both, since a lap's quote arrives far faster than the ledger takes to read.
const bills = new Map();

export async function bill(id) {
  const at = id || state.active;
  if (!at) return;
  const flying = bills.get(at);
  if (flying) return flying;
  const asked = call("usage", { session: at })
    .then((usage) => {
      ensure(at).usage = usage;
      announce("bill");
    })
    .catch(failed)
    .finally(() => bills.delete(at));
  bills.set(at, asked);
  return asked;
}

export async function pools(where) {
  try {
    state.pools = await call("pools", where ? { cwd: where } : {});
    announce("capsule");
  } catch (e) {
    failed(e);
  }
}

// What one directory holds: the completer's and the draft's one look at the machine.
export function listing(where, path) {
  const payload = {};
  if (where) payload.cwd = where;
  if (path) payload.path = path;
  return local("list", payload);
}

// What the pages a round cites call themselves: the door reads them, since a page may not read another site's head.
export function citeTitles(urls) {
  return local("title", { urls });
}

// The branch and two change counts of one directory; empty outside a repository.
export function gitStatus(cwd) {
  return local("git", { cwd });
}

// Safe model split at the first colon only, so an address naming a tag of its own keeps it.
function parseModel(addr) {
  const at = (addr || "").indexOf(":");
  if (at < 0) return { provider: "", model: addr || "" };
  return { provider: addr.slice(0, at), model: addr.slice(at + 1) };
}

// One conversation made on the server, then entered: a draft becomes a session here and nowhere else.
export async function create(where, model, effort, profile) {
  try {
    const ask = { cwd: where || "~", fallback: !where, effort };
    if (model) ask.model = parseModel(model);
    if (profile) ask.profile = profile;
    const answer = await post("init", ask);
    state.draft = null;
    await refresh();
    return answer.session;
  } catch (e) {
    failed(e);
  }
}

export async function remove(id) {
  try {
    await post("delete", { session: id });
    const inTree = state.session && (state.session.branches || []).some((b) => b.id === id);
    if (state.active === id || inTree) {
      state.active = null;
      state.session = null;
      keep(null);
    }
    state.byId.delete(id);
    await refresh();
  } catch (e) {
    failed(e);
  }
}

export function interrupt() {
  const held = state.session;
  if (!held) return;
  post("interrupt", { session: held.id }).catch(failed);
}

// Answer one pending tool approval request on a session.
export function decideAudit(session, id, decision, reason) {
  const payload = { session, id, decision };
  const text = typeof reason === "string" ? reason.trim() : "";
  if (text) payload.reason = text;
  return post("audit", payload).catch(failed);
}
// One meta write: the conversation it lands on, the field it changes, and the change itself.
function meta(session, name, content) {
  return post("meta", { name, session, content: { session, ...content } });
}
// The three writes land on this conversation's own row; the signal skips the writer, so this side updates it.
function header(name, content, onto) {
  const held = state.session;
  if (!held) return Promise.resolve(false);
  return meta(held.id, name, content)
    .then(() => {
      held.meta = { ...held.meta, ...onto };
      announce("rail");
      if (name !== "effort") refresh();
      return true;
    })
    .catch((e) => {
      failed(e);
      return false;
    });
}

// A row's name is written on that row: the one on screen, or another the rail names.
export function rename(name, id) {
  const held = state.session;
  if (!id || (held && held.id === id)) {
    header("name", { name: name || null }, { name: name || null });
    return;
  }
  meta(id, "name", { name: name || null })
    .then(() => refresh())
    .catch(failed);
}

// The directory moves; its landed form is the server's answer, so the held row takes it directly and redraws the capsule.
export async function move(path) {
  const held = state.session;
  if (!held) return false;
  try {
    const answer = await meta(held.id, "cwd", { path });
    const landed = answer && typeof answer.cwd === "string" ? answer.cwd : path;
    held.meta = { ...held.meta, cwd: landed };
    announce("capsule");
    announce("rail");
    refresh();
    return true;
  } catch (e) {
    failed(e);
    return false;
  }
}

// Cut the conversation back to one block. The page has already cut itself; this is the write that makes it the
// conversation's own truth, and its answer is only the receipt that it landed.
export function rewind(session, turn, block) {
  return meta(session, "rewind", { turn, block });
}

export async function switchModel(address) {
  const held = state.session;
  if (!held) return;
  const { provider, model } = parseModel(address);
  try {
    await entry(address);
    await meta(held.id, "switch", { model: { provider, model } });
    held.meta = { ...held.meta, provider, model };
    held.effort = "auto";
    announce("capsule");
  } catch (e) {
    failed(e);
  }
}

export function setRung(rung) {
  if (state.session) {
    state.session.effort = rung;
    if (state.session.meta) state.session.meta.effort = rung;
    header("effort", { effort: rung }, { effort: rung });
  } else if (state.draft) {
    state.draft.effort = rung;
    announce("capsule");
  }
}

export function setProfile(name) {
  if (state.session) {
    failed(new Error("/profile only applies before a session starts"));
    return;
  }
  const picked = String(name || "").trim() || null;
  slot().profile = picked;
  announce("capsule");
}

export function defaultModel(address) {
  const { provider, model } = parseModel(address);
  post("default_model", { model: { provider, model } })
    .then(() => pools())
    .catch(failed);
}

// The retention a compaction line names: `20k` characters, `18` blocks; any other head leaves the whole line as the focus.
function keepOf(said) {
  const text = String(said || "").trim();
  if (!text) return { retention: null, focus: "" };
  const [head, ...rest] = text.split(/\s+/);
  const focus = rest.join(" ").trim();
  const scaled = head.match(/^(\d+)[kK]$/);
  if (scaled) return { retention: { chars: Number(scaled[1]) * 1000 }, focus };
  if (/^\d+$/.test(head)) return { retention: { blocks: Number(head) }, focus };
  return { retention: null, focus: text };
}

export function compact(said) {
  const held = state.session;
  if (!held) {
    failed(new Error("/compact needs a session"));
    return;
  }
  const { retention, focus } = keepOf(said);
  const payload = { session: held.id };
  if (retention) payload.retention = retention;
  if (focus) payload.focus = focus;
  // The issuer is not told by the stream: it marks the round its own turn number names, and takes the context before it folds.
  subscribe("compact", payload)
    .then((reply) => {
      held.compacting = { turn: reply.turn, before: null, after: null };
      announce();
      bill(held.id).then(() => {
        if (held.compacting && held.compacting.turn === reply.turn && held.usage) {
          held.compacting.before = held.usage.context;
        }
      });
    })
    .catch(failed);
}

// The model table this page reads for context size and thinking rungs, and the one address it asks about.
const entries = new Map();

// The model a draft would open with when the page has none of its own: the server's default.
export async function fallbackModel() {
  try {
    const answer = await call("config", {
      key: "config.server.api.defaultModel",
    });
    if (answer.value) return String(answer.value);
  } catch {}
  return null;
}

export async function entry(address) {
  if (!address) return null;
  if (entries.has(address)) return entries.get(address);
  try {
    const answer = await call("config", { key: "models.model." + address });
    entries.set(address, answer.value || null);
  } catch {
    entries.set(address, null);
  }
  announce("capsule");
  return entries.get(address);
}

export function contextWindow() {
  const found = address() && entries.get(address());
  return (found && found.contextWindow) || 0;
}

export function autoCompact() {
  const found = address() && entries.get(address());
  return (found && found.autoCompact) || 0;
}

export async function windowed() {
  await entry(address());
}

export function rungs() {
  const found = address() && entries.get(address());
  const list = (found && found.reasoningEfforts) || [];
  return ["auto"].concat(list);
}
