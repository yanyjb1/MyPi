// The reader's place in the transcript: following the newest round, paging towards either edge, and landing a jump.
// The window itself is `window.js`'s business; this is the hand that turns it.

import { at } from "../../core/template.js";
import { state } from "../../core/store.js";
import { blocks } from "../../core/api.js";
import { bounds, jumpRanges, loaded, prefetchNeeded } from "./window.js";
import { draw } from "./sheet.js";
import { moved, settle } from "../../core/view.js";

// The round at the top of the reading column: the turns last laid down, in order, so a scroll never asks the
// transcript what it holds.
function head(chat) {
  const held = state.session;
  if (!held || !held.heads) return null;
  const top = chat.getBoundingClientRect().top + 8;
  for (const row of held.heads) {
    if (row.node.isConnected && row.node.getBoundingClientRect().bottom > top) {
      return row.turn;
    }
  }
  return null;
}

function checkPrefetch(held, isTop) {
  const needed = prefetchNeeded(held, isTop ? "top" : "bottom");
  if (needed.length) blocks(held.id, needed);
}

export function follow() {
  const chat = at("chat");
  let lastScrollTop = chat.scrollTop;
  // A scroll says where the reader is many times a second, and reading every round's place is a layout of the whole column: the work waits for the frame and happens once.
  let queued = 0;
  // The window last laid, so a scroll that stays inside it does no work at all.
  let lay = { id: null, lo: 0, hi: -1 };
  chat.addEventListener("scroll", () => {
    if (!state.session || moved()) return;
    const isUp = chat.scrollTop < lastScrollTop;
    lastScrollTop = chat.scrollTop;
    if (queued) return;
    queued = requestAnimationFrame(() => {
      queued = 0;
      const held = state.session;
      if (!held || !held.heads) return;
      state.pinned = chat.scrollHeight - chat.scrollTop - chat.clientHeight < 48;
      const seen = head(chat);
      if (seen != null) held.anchor = seen;

      if (isUp && chat.scrollTop < 480) checkPrefetch(held, true);
      else if (!isUp && chat.scrollHeight - chat.scrollTop - chat.clientHeight < 480) {
        checkPrefetch(held, false);
      }

      // The window is derived from where the reader stands, so it is laid again only when that window moved.
      const [lo, hi] = bounds(held);
      if (lo !== lay.lo || hi !== lay.hi || lay.id !== held.id) {
        lay = { id: held.id, lo, hi };
        draw();
      }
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
    checkPrefetch(held, isUp);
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
  held.view.delete(turn);

  const needed = jumpRanges(held, turn);
  if (!loaded(held, round)) (round.ranges || []).forEach((r) => needed.push(r));
  if (needed.length) await blocks(held.id, needed);

  draw();
  const node = at("sheet").querySelector('[data-turn="' + turn + '"]');
  if (node) {
    const top = at("chat").scrollTop + node.getBoundingClientRect().top - at("chat").getBoundingClientRect().top - 8;
    settle(at("chat"), top);
  }
}

export function latest() {
  const held = state.session;
  if (!held) return;
  state.pinned = true;
  draw();
  settle(at("chat"), at("chat").scrollHeight);
}
