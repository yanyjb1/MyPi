// The one shell every block wears: the body it is, the inline branch switcher when forked, and the quiet acts under it.

import { build, ref } from "../../core/template.js";
import { enter } from "./list.js";
import { cut } from "./rewind.js";

// What each unit's copy button would put on the clipboard, by the unit node.
const sources = new WeakMap();

let wired = false;

export function branchNav(fork) {
  const nav = document.createElement("span");
  nav.className = "branch-nav";
  const prev = document.createElement("button");
  prev.type = "button";
  prev.className = "branch-btn";
  prev.textContent = "<";
  prev.title = "previous branch";
  if (fork.prev != null) prev.dataset.target = String(fork.prev);
  else prev.disabled = true;

  const label = document.createElement("span");
  label.className = "branch-pos";
  label.textContent = `${fork.index + 1} / ${fork.total}`;

  const next = document.createElement("button");
  next.type = "button";
  next.className = "branch-btn";
  next.textContent = ">";
  next.title = "next branch";
  if (fork.next != null) next.dataset.target = String(fork.next);
  else next.disabled = true;

  nav.append(prev, label, next);
  return nav;
}

export function unit(inner, opts = {}) {
  const node = build("tpl-unit");
  ref(node, "body").append(inner);
  const foot = ref(node, "foot");
  if (opts.copy != null) {
    sources.set(node, String(opts.copy));
    foot.append(build("tpl-act-copy"));
  }
  attachMeta(node, opts);
  return node;
}

// Attach settled turn/block identity, rewind action, and fork switcher onto an existing unit in place.
export function attachMeta(node, opts = {}) {
  const foot = ref(node, "foot");
  if (!foot) return;
  if (opts.fork && !foot.querySelector(".branch-nav")) {
    foot.prepend(branchNav(opts.fork));
  }
  // A block still in the running round has no id, so there is nothing yet for a rewind to stop at.
  if (opts.block != null) {
    node.dataset.turn = String(opts.turn);
    node.dataset.block = String(opts.block);
    if (!foot.querySelector(".unit-act.rewind")) {
      foot.append(build("tpl-act-rewind"));
    }
  }
  foot.hidden = !foot.children.length;
}

// The text a growing unit would copy: a piece of a running round says more each frame.
export function source(node, said) {
  if (sources.has(node)) sources.set(node, String(said ?? ""));
}

// One listener for the whole page: branch switching, code block copy, unit copy, and unit rewind.
export function wire() {
  if (wired) return;
  wired = true;
  document.addEventListener("click", (event) => {
    const branchBtn = event.target.closest(".branch-btn");
    if (branchBtn && branchBtn.dataset.target) {
      const target = Number(branchBtn.dataset.target);
      if (Number.isSafeInteger(target) && target > 0) enter(target);
      return;
    }
    const code = event.target.closest(".code-copy");
    if (code) {
      const part = code.closest(".tool-part");
      if (part) say(part.dataset.copy || ref(part, "out").textContent || "", code);
      else say(code.closest(".code-block").querySelector("pre").textContent || "", code);
      return;
    }
    const act = event.target.closest(".unit-act");
    if (!act) return;
    const node = act.closest(".unit");
    if (!node) return;
    if (act.classList.contains("copy")) {
      say(sources.get(node) || "", act);
    } else if (act.classList.contains("rewind")) {
      cut(Number(node.dataset.turn), Number(node.dataset.block));
    }
  });
}

// A copy that landed says so for a moment, and one that did not leaves the label as it was.
function say(text, button) {
  navigator.clipboard?.writeText(text).catch(() => {});
  const label = button.querySelector("span");
  if (!label) return;
  const was = label.dataset.was || label.textContent;
  label.dataset.was = was;
  label.textContent = "ok";
  button.classList.add("done");
  setTimeout(() => {
    label.textContent = was;
    button.classList.remove("done");
  }, 1200);
}
