// The reader's place along the single transcript axis: following the tail, prefetching near edges, and landing jumps.

import { at } from "../../core/template.js";
import { state } from "../../core/store.js";
import { blocks } from "../../core/api.js";
import { jumpRanges, loaded, prefetchNeeded } from "./window.js";
import { draw, hydrateTurn } from "./sheet.js";
import { moved, settle } from "../../core/view.js";

// Find the turn currently sitting at the top of the reading viewport by checking only hydrated turns.
function topTurn(chat, held) {
  const top = chat.getBoundingClientRect().top + 8;
  for (const [turn, node] of held.mounted) {
    if (node.dataset.state === "ready" && node.isConnected && node.getBoundingClientRect().bottom > top) {
      return turn;
    }
  }
  return null;
}

function checkPrefetch(held, isTop) {
  const needed = prefetchNeeded(held, isTop ? "top" : "bottom", held.anchor);
  if (needed.length) blocks(held.id, needed);
}

export function follow() {
  const chat = at("chat");
  let lastScrollTop = chat.scrollTop;
  let queued = 0;

  chat.addEventListener("scroll", () => {
    if (!state.session || moved()) return;
    const isUp = chat.scrollTop < lastScrollTop;
    lastScrollTop = chat.scrollTop;
    if (queued) return;
    queued = requestAnimationFrame(() => {
      queued = 0;
      const held = state.session;
      if (!held) return;
      const distBottom = chat.scrollHeight - chat.scrollTop - chat.clientHeight;
      state.pinned = distBottom < 48;
      const seen = topTurn(chat, held);
      if (seen != null) held.anchor = seen;
      if (isUp && chat.scrollTop < 480) checkPrefetch(held, true);
      else if (!isUp && distBottom < 480) checkPrefetch(held, false);
    });
  });

  // A page step of the reader's own, held to one a moment so a held key does not run away.
  let lastPageTime = 0;
  window.addEventListener("keydown", (event) => {
    if (event.key !== "PageUp" && event.key !== "PageDown") return;
    event.preventDefault();
    const now = performance.now();
    if (now - lastPageTime < 50) return;
    lastPageTime = now;
    const held = state.session;
    if (!held) return;
    const isUp = event.key === "PageUp";
    const step = chat.clientHeight * 0.85;
    chat.scrollTop += isUp ? -step : step;
  });
}

export async function jump(turn) {
  const held = state.session;
  if (!held) return;
  const round = held.structure.find((one) => one.turn === turn);
  if (!round) return;
  state.pinned = false;
  held.anchor = turn;

  const needed = jumpRanges(held, turn);
  if (!loaded(held, round)) (round.ranges || []).forEach((r) => needed.push(r));
  if (needed.length) await blocks(held.id, needed);

  draw();
  const node = hydrateTurn(turn) || held.mounted.get(turn);
  if (node && node.isConnected) {
    const chat = at("chat");
    const top = chat.scrollTop + node.getBoundingClientRect().top - chat.getBoundingClientRect().top - 8;
    settle(chat, top);
  }
}

export function latest() {
  const held = state.session;
  if (!held) return;
  state.pinned = true;
  draw();
  settle(at("chat"), at("chat").scrollHeight);
}
