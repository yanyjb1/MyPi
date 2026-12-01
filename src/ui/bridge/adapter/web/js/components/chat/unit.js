// The one shell every block wears: the body it is, and the row of quiet acts under it. Copy reads the block's own
// markdown; rewind cuts the conversation back to the block, and the server is told afterwards.

import { build, ref } from "../../core/template.js";
import { cut } from "./rewind.js";

// What each unit's copy button would put on the clipboard, by the unit node.
const sources = new WeakMap();

let wired = false;

export function unit(inner, opts = {}) {
  const node = build("tpl-unit");
  ref(node, "body").append(inner);
  const foot = ref(node, "foot");
  if (opts.copy != null) {
    sources.set(node, String(opts.copy));
    foot.append(build("tpl-act-copy"));
  }
  // A block still in the running round has no id, so there is nothing yet for a rewind to stop at.
  if (opts.block != null) {
    node.dataset.turn = String(opts.turn);
    node.dataset.block = String(opts.block);
    foot.append(build("tpl-act-rewind"));
  }
  foot.hidden = !foot.children.length;
  return node;
}

// The text a growing unit would copy: a piece of a running round says more each frame.
export function source(node, said) {
  if (sources.has(node)) sources.set(node, String(said ?? ""));
}

// One listener for the whole page: a code block's copy, a unit's copy, a unit's rewind.
export function wire() {
  if (wired) return;
  wired = true;
  document.addEventListener("click", (event) => {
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
