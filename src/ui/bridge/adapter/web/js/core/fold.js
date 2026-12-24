// The two global folds: every tool card and compaction summary on one target, every thought on its own; a block built after a broadcast reads the target here.

import { hold } from "./view.js";
import { state } from "./store.js";

// Line every tool card and every compaction summary up to the tools target.
function applyTools() {
  const open = state.fold.tools;
  for (const card of document.querySelectorAll("details.tool-card")) card.open = open;
  for (const fold of document.querySelectorAll(".compact-fold")) fold.dataset.open = open ? "1" : "0";
  const btn = document.getElementById("fold-tools-btn");
  if (btn) {
    btn.dataset.open = open ? "1" : "0";
    btn.setAttribute("aria-pressed", String(open));
  }
}

// Line every thought up to the think target.
function applyThink() {
  const open = state.fold.think;
  for (const think of document.querySelectorAll("details.think")) think.open = open;
  const btn = document.getElementById("fold-think-btn");
  if (btn) {
    btn.dataset.open = open ? "1" : "0";
    btn.setAttribute("aria-pressed", String(open));
  }
}

// Flip the tools target and align what stands now, holding the reader's place.
export function toggleTools() {
  state.fold.tools = !state.fold.tools;
  hold(applyTools);
}

// Flip the think target and align what stands now, holding the reader's place.
export function toggleThink() {
  state.fold.think = !state.fold.think;
  hold(applyThink);
}
