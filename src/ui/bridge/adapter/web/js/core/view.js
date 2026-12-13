// The reading viewport: writing its scroll without the page reading back its own move, and holding the reader's place across a change that moves the sheet under them.

import { at } from "./template.js";
import { state } from "./store.js";

// Set while the page moves itself, so its own scroll write is never read back as the reader scrolling.
let moving = false;
export const moved = () => moving;

export function settle(chat, where) {
  moving = true;
  chat.scrollTop = where;
  requestAnimationFrame(() => {
    moving = false;
  });
}

// Hold the reader's place across a change that moves the sheet under them: at the tail the newest round stays at the foot, elsewhere the round at the top is put back where it stood.
export function hold(run, chat = at("chat")) {
  const sheet = at("sheet");
  const held = state.session;
  const pinned = state.pinned;
  let turn = null;
  let top = 0;
  if (held && !pinned) {
    const edge = chat.getBoundingClientRect().top;
    for (const row of held.heads || []) {
      const node = row.node;
      if (node && node.parentNode === sheet && node.getBoundingClientRect().bottom > edge) {
        turn = row.turn;
        top = node.getBoundingClientRect().top;
        break;
      }
    }
  }
  run();
  if (pinned) settle(chat, chat.scrollHeight);
  else if (turn != null) {
    const node = held.view.get(turn);
    if (node && node.parentNode === sheet) {
      const delta = node.getBoundingClientRect().top - top;
      if (delta) settle(chat, chat.scrollTop + delta);
    }
  }
}
