// The capsule under the box: the directory, the branch, the ring of context, what the session has spent, and the engine the model is picked on; each widget redraws itself alone, and the box above them is `input.js`'s business.

import { at, build, clear, ref, text } from "../../core/template.js";
import { autoCompact, compact, contextWindow, gitStatus, interrupt, rungs, setRung, switchModel } from "../../core/api.js";
import { address, announce, cwd, slot, state } from "../../core/store.js";
import { back } from "../chat/list.js";
import { takeBack } from "./talk.js";
import { money } from "../../core/format.js";

const CIRCUMFERENCE = 56.5; // 2 * PI * 9 ≈ 56.55
let hideTimer = 0;
let gitWhere = null; // The directory the last git read answered for.
let gitSeq = 0; // Orders reads so an older answer never overwrites a newer one.
let gitBusy = false; // The round state the last draw saw, so a round's end is a fresh read.

function updateRing(context, size, compactAt) {
  const ring = at("context-ring");
  if (!ring) return;
  const arc = at("context-arc");
  const zone = at("context-zone");
  const hasMark = size > 0 && compactAt > 0 && compactAt < size;
  if (zone) {
    zone.hidden = !hasMark;
    if (hasMark) {
      const safe = CIRCUMFERENCE * (compactAt / size);
      const rest = CIRCUMFERENCE - safe;
      zone.style.strokeDasharray = `${rest} ${CIRCUMFERENCE}`;
      zone.style.strokeDashoffset = String(-safe);
    }
  }
  const suffix = hasMark ? ` · Auto-compact at ${compactAt}` : "";
  if (!context || !size) {
    ring.title = `Context usage: 0%${suffix} · Click to compact`;
    if (arc) arc.style.strokeDashoffset = String(CIRCUMFERENCE);
    return;
  }
  const ratio = Math.min(Math.max(context / size, 0), 1);
  const pct = Math.round(ratio * 100);
  ring.title = `Context: ${pct}% (${context}/${size})${suffix} · Click to compact`;
  if (arc) arc.style.strokeDashoffset = String(CIRCUMFERENCE * (1 - ratio));
}

export function showCwdFeedback(success) {
  const badge = at("cwd-status");
  if (!badge) return;
  clearTimeout(hideTimer);
  badge.textContent = success ? "(changed)" : "(unchanged)";
  badge.className = "cwd-status " + (success ? "changed" : "unchanged");
  badge.dataset.show = "1";
  hideTimer = setTimeout(() => {
    badge.dataset.show = "0";
  }, 1600);
}

function updateEffort(held) {
  const btn = at("effort-btn");
  const divider = at("capsule-divider");
  if (!btn) return;
  const list = rungs();
  const capable = list.length >= 2;
  btn.hidden = !capable;
  if (divider) divider.hidden = !capable;
  // The capsule itself reads the same fact, so a model with no effort is a capsule with no sleeve for one: the hidden button alone left the capsule as wide as the widest model name, with nothing inside that width.
  const capsule = at("engine-capsule");
  if (capsule) capsule.dataset.effort = capable ? "1" : "0";
  if (!capable) return;
  const live = (held && held.effort) || (state.draft && state.draft.effort) || "auto";
  btn.dataset.effort = live;
  const said = at("effort-text");
  if (said) said.textContent = live;
  btn.title = `Thinking effort: ${live} · Scroll or Click to cycle`;
}

function cycleEffort(delta = 1) {
  const list = rungs();
  if (list.length < 2) return;
  const held = state.session;
  const live = (held && held.effort) || (state.draft && state.draft.effort) || "auto";
  const idx = Math.max(list.indexOf(live), 0);
  const next = list[(idx + delta + list.length) % list.length];
  const btn = at("effort-btn");
  if (btn) btn.dataset.effort = next;
  const said = at("effort-text");
  if (said) said.textContent = next;
  setRung(next);
}

let modelHover = -1;

function modelOptions(picked) {
  const list = (state.pools && state.pools.models) || [];
  const options = list.map((m) => ({
    address: m.address,
    name: m.name || m.address,
    provider: m.provider || "",
  }));
  if (picked && !options.some((m) => m.address === picked)) {
    options.push({ address: picked, name: picked, provider: "" });
  }
  return options;
}

function closeModelMenu() {
  const menu = at("model-menu");
  const btn = at("model");
  if (!menu || menu.hidden) return;
  menu.hidden = true;
  if (btn) btn.setAttribute("aria-expanded", "false");
  modelHover = -1;
}

function chooseModel(picked) {
  closeModelMenu();
  if (!picked || picked === address()) return;
  if (state.session) switchModel(picked);
  else {
    const held = slot();
    held.model = picked;
    held.effort = "auto";
    announce();
  }
}

function highlightModel(index) {
  const menu = at("model-menu");
  if (!menu) return;
  const rows = menu.querySelectorAll(".item");
  if (!rows.length) return;
  modelHover = Math.min(Math.max(index, 0), rows.length - 1);
  rows.forEach((row, i) => {
    row.dataset.on = i === modelHover ? "1" : "0";
  });
  rows[modelHover].scrollIntoView({ block: "nearest" });
}

function openModelMenu() {
  const menu = at("model-menu");
  const btn = at("model");
  if (!menu || !btn || btn.disabled) return;
  models(address(), true);
  menu.hidden = false;
  btn.setAttribute("aria-expanded", "true");
  const rows = menu.querySelectorAll(".item");
  const current = Array.from(rows).findIndex((row) => row.dataset.on === "1");
  modelHover = Math.max(current, 0);
  if (rows[modelHover]) rows[modelHover].scrollIntoView({ block: "nearest" });
}

// The model picker: a themed listbox matching the page's popovers, one item per model.
function models(picked, force = false) {
  const box = at("model");
  const label = at("model-label");
  const menu = at("model-menu");
  const options = modelOptions(picked);
  const active = picked || (options[0] && options[0].address) || "";
  const stamp = active + "|" + options.map((one) => one.address).join(",");
  if (!force && box.dataset.stamp === stamp) return;
  box.dataset.stamp = stamp;
  if (!options.length) {
    if (label) label.textContent = "no models";
    box.title = "";
    box.disabled = true;
    closeModelMenu();
    if (menu) clear(menu);
    return;
  }
  box.disabled = false;
  const current = options.find((m) => m.address === active) || options[0];
  if (label) label.textContent = current.name;
  box.title = current.provider ? current.provider + " · " + current.name : current.name;
  if (!menu) return;
  clear(menu);
  options.forEach((m, index) => {
    const node = build("tpl-menu-item");
    node.setAttribute("role", "option");
    const selected = m.address === active;
    node.dataset.on = selected ? "1" : "0";
    node.dataset.value = m.address;
    node.setAttribute("aria-selected", selected ? "true" : "false");
    text(node, "name", m.name);
    if (m.provider) text(node, "detail", m.provider);
    else node.querySelector('[data-ref="detail"]').remove();
    node.addEventListener("mouseenter", () => {
      modelHover = index;
    });
    node.addEventListener("click", (e) => {
      e.stopPropagation();
      chooseModel(m.address);
    });
    menu.append(node);
  });
}

// The box or the notice, whichever this conversation earns: one slot, and this side puts one of the two in it. A conversation a task call spawned takes no messages, so it shows the words and the way back instead of a box that could not send.
function standing() {
  const box = at("composer");
  const readonly = box.querySelector(".readonly");
  const spawned = Boolean(state.session && state.session.under);
  const boxed = at("deck");
  boxed.hidden = spawned;
  at("queue").hidden = spawned;
  if (spawned && !readonly) {
    const notice = build("tpl-readonly");
    notice.querySelector(".back").addEventListener("click", back);
    notice.querySelector(".stop").addEventListener("click", () => interrupt());
    box.append(notice);
  } else if (!spawned && readonly) {
    readonly.remove();
  }
  const activeReadonly = box.querySelector(".readonly");
  if (activeReadonly) {
    const stopBtn = activeReadonly.querySelector(".stop");
    if (stopBtn) stopBtn.hidden = !(state.session && state.session.busy);
  }
}

function paintGit(answer) {
  const box = at("git");
  if (!box) return;
  const branch = answer && answer.branch;
  const unstaged = (answer && answer.unstaged) || 0;
  const staged = (answer && answer.staged) || 0;
  at("git-branch").textContent = branch || "";
  box.dataset.dirty = branch && unstaged + staged > 0 ? "1" : "0";
  box.dataset.on = branch ? "1" : "0";
  const raw = at("git-unstaged");
  raw.textContent = "?" + unstaged;
  raw.hidden = !branch || unstaged <= 0;
  const stg = at("git-staged");
  stg.textContent = "+" + staged;
  stg.hidden = !branch || staged <= 0;
}

// The capsule's git face, read from the door: a new directory, and the end of a round, each earn one read.
function updateGit(where) {
  const box = at("git");
  if (!box) return;
  const busy = Boolean(state.session && state.session.busy);
  const settled = gitBusy && !busy;
  gitBusy = busy;
  if (!where) {
    gitWhere = null;
    paintGit(null);
    return;
  }
  if (!settled && where === gitWhere) return;
  gitWhere = where;
  const seq = ++gitSeq;
  gitStatus(where)
    .then((answer) => {
      if (seq === gitSeq) paintGit(answer);
    })
    .catch(() => {
      if (seq === gitSeq) paintGit(null);
    });
}

export function draw() {
  standing();
  const held = state.session;
  const field = at("cwd");
  if (field.readOnly) {
    const path = cwd();
    if (field.value !== path) field.value = path;
    field.scrollLeft = field.scrollWidth;
    field.title = path || "double click to change the directory";
  }
  models(address());
  updateEffort(held);
  updateGit(cwd());
  const usage = held && held.usage;
  at("spend").textContent = usage && usage.cny ? (usage.multiplied ? "！" : "") + money(usage.cny) : "";
  updateRing(usage && usage.context, contextWindow(), autoCompact());
  // The queue is written as its own lines, one per held message: one line of joined text grows into a paragraph
  // inside a box that must stay the box's own height.
  const queue = at("queue");
  const said = (held && held.queued) || [];
  const sig = said.map((one) => (typeof one === "string" ? one : one.text)).join("\0");
  if (queue.dataset.sig !== sig) {
    queue.dataset.sig = sig;
    queue.replaceChildren(
      ...said.map((item, idx) => {
        const line = typeof item === "string" ? item : item.text;
        const node = build("tpl-queue-line");
        node.title = line;
        ref(node, "idx").textContent = String(idx + 1);
        ref(node, "text").textContent = line;
        if (idx === said.length - 1) {
          const btn = ref(node, "take");
          btn.hidden = false;
          if (matchMedia("(pointer: coarse)").matches) btn.textContent = "↩";
          btn.addEventListener("click", () => takeBack());
        }
        return node;
      }),
    );
  }
}

export const where = cwd;

export function wire() {
  at("model").addEventListener("click", (e) => {
    e.stopPropagation();
    const menu = at("model-menu");
    if (menu && menu.hidden) openModelMenu();
    else closeModelMenu();
  });

  const KEY_HANDLERS = {
    ArrowDown: () => highlightModel(modelHover + 1),
    ArrowUp: () => highlightModel(modelHover - 1),
    Enter: () => {
      const menu = at("model-menu");
      const chosen = menu && menu.querySelectorAll(".item")[modelHover];
      if (chosen) chooseModel(chosen.dataset.value);
    },
    Escape: closeModelMenu,
  };

  at("model").addEventListener("keydown", (e) => {
    const menu = at("model-menu");
    if (!menu || menu.hidden) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        openModelMenu();
      }
      return;
    }
    const fn = KEY_HANDLERS[e.key];
    if (!fn) return;
    e.preventDefault();
    fn();
  });

  document.addEventListener("click", (e) => {
    const capsule = at("engine-capsule");
    if (capsule && !capsule.contains(e.target)) closeModelMenu();
  });

  const ring = at("context-ring");
  if (ring) ring.addEventListener("click", () => compact());

  const btn = at("effort-btn");
  if (btn) {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      cycleEffort(1);
    });
    btn.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        e.stopPropagation();
        cycleEffort(e.deltaY > 0 ? 1 : -1);
      },
      { passive: false },
    );
  }

  document.addEventListener("keydown", (e) => {
    // Avoid browser Alt+E menu collision on Linux/Firefox by supporting Ctrl+Alt+E.
    if (e.ctrlKey && e.altKey && (e.key === "e" || e.key === "E")) {
      e.preventDefault();
      cycleEffort(1);
    }
  });
}
