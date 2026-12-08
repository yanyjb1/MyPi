// The two global folds: every tool card and compaction summary on one target, every thought on its own; a block built after a broadcast reads the target here.

import { state } from "./store.js";

// Line every tool card and every compaction summary up to the tools target.
export function applyTools() {
  const open = state.fold.tools;
  for (const card of document.querySelectorAll("details.tool-card")) card.open = open;
  for (const fold of document.querySelectorAll(".compact-fold")) fold.dataset.open = open ? "1" : "0";
  const btn = document.getElementById("fold-tools-btn");
  if (btn) btn.dataset.open = open ? "1" : "0";
}

// Line every thought up to the think target.
export function applyThink() {
  const open = state.fold.think;
  for (const think of document.querySelectorAll("details.think")) think.open = open;
  const btn = document.getElementById("fold-think-btn");
  if (btn) btn.dataset.open = open ? "1" : "0";
}

// Flip the tools target and align what stands now.
export function toggleTools() {
  state.fold.tools = !state.fold.tools;
  applyTools();
}

// Flip the think target and align what stands now.
export function toggleThink() {
  state.fold.think = !state.fold.think;
  applyThink();
}
