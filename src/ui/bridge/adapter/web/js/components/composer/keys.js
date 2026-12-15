// What the box says: what the composer claims, what the popover claims first, and what leaves it. A line that names a
// command is the page's own business; anything else is a message, and a draft's first message makes its session.

import { at } from "../../core/template.js";
import { closePanel, state } from "../../core/store.js";
import { interrupt } from "../../core/api.js";
import { empty, unwrapChip, value } from "./say.js";
import { summon } from "./summon.js";
import { flushOnUnload, saveBoxDraft, send, takeBack } from "./talk.js";
import { isDraft, speak } from "../chat/list.js";
import { accept, close, complete, isOpen, move as movePick } from "./path.js";

async function submit() {
  const text = value(at("say"));
  if (!text.trim()) return;
  if (summon(text)) {
    empty(at("say"));
    saveBoxDraft();
    return;
  }
  empty(at("say"));
  saveBoxDraft();
  close();
  if (isDraft()) await speak(text);
  else send(text);
}

// Find an adjacent chip to unwrap (Backspace from its right) or remove (Delete from its left).
function adjacentChip(range, forward) {
  let node = range.startContainer;
  if (node.nodeType === Node.TEXT_NODE) {
    if (forward) {
      if (range.startOffset < node.textContent.length) return null;
      node = node.nextSibling;
    } else {
      if (range.startOffset > 0) return null;
      node = node.previousSibling;
    }
  } else {
    node = forward ? node.childNodes[range.startOffset] || null : node.childNodes[range.startOffset - 1] || null;
  }
  while (node && node.nodeType === Node.TEXT_NODE && node.textContent.length === 0) {
    node = forward ? node.nextSibling : node.previousSibling;
  }
  if (node && node.nodeType !== Node.TEXT_NODE && node.classList && node.classList.contains("chip-token")) {
    return node;
  }
  return null;
}

function wholeChip(event, forward) {
  const picked = window.getSelection();
  if (!picked || !picked.rangeCount) return false;
  const range = picked.getRangeAt(0);
  if (!range.collapsed) return false;
  const chip = adjacentChip(range, forward);
  if (!chip) return false;
  event.preventDefault();
  if (forward) chip.remove();
  else unwrapChip(chip);
  complete(at("say"));
  return true;
}

// The arrows, Tab and Enter belong to the popover while it stands; everything else falls through.
function claimed(event) {
  if (!isOpen()) return false;
  if (event.key === "ArrowDown") {
    event.preventDefault();
    movePick(1);
    return true;
  }
  if (event.key === "ArrowUp") {
    event.preventDefault();
    movePick(-1);
    return true;
  }
  if (event.key === "Tab" || event.key === "Enter") {
    event.preventDefault();
    accept();
    return true;
  }
  if (event.key === "Escape") {
    event.preventDefault();
    close();
    return true;
  }
  return false;
}

export function keys() {
  const box = at("say");

  box.addEventListener("keydown", (event) => {
    if (claimed(event)) return;
    if (event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && event.key === "ArrowUp") {
      if (takeBack()) {
        event.preventDefault();
        complete(at("say"));
      }
      return;
    }
    if (event.key === "Backspace" && wholeChip(event, false)) return;
    if (event.key === "Delete" && wholeChip(event, true)) return;
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing && !matchMedia("(pointer: coarse)").matches) {
      event.preventDefault();
      submit();
    }
  });

  box.addEventListener("input", () => {
    saveBoxDraft();
    complete(at("say"));
  });
  box.addEventListener("blur", () => setTimeout(close, 120));

  window.addEventListener("pagehide", flushOnUnload);

  // The directory field completes its own word: Tab and Enter pick from the same popover.
  at("cwd").addEventListener("blur", () => setTimeout(close, 120));

  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && state.panel.open) {
      event.preventDefault();
      closePanel();
    }
    if (event.key === "." && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      interrupt();
    }
  });
}

export { submit };
