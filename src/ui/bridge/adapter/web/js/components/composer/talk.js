// One message out: a new round through `subscribe`, and a queued line through the single-slot `mailbox` while a round
// is running. Only the queue's head sits in the server's slot; the rest wait here until the slot opens.

import { mailbox, opening } from "../../core/api.js";
import { announce, draftKey, failed, loadDraft, saveDraft, state } from "../../core/store.js";
import { at } from "../../core/template.js";
import { empty, prependText, setText, value } from "./say.js";

function returnWords(sessionId, text) {
  if (!text) return;
  if (state.active === sessionId && !(state.session && state.session.under)) {
    const box = at("say");
    if (box) {
      prependText(box, text);
      saveDraft(draftKey(sessionId), value(box));
      return;
    }
  }
  const key = draftKey(sessionId);
  const existing = loadDraft(key);
  saveDraft(key, existing ? text + "\n" + existing : text);
}

// Keep the server's single mailbox slot aligned with the queue's head.
export function syncSlot(held) {
  if (!held) return;
  if (held.queued.length > 0 && !held.inSlot) {
    const head = held.queued[0];
    held.inSlot = true;
    const payload = { session: held.id, text: head.text, effort: held.effort || "auto" };
    if (head.prefix) payload.prefix = head.prefix;
    mailbox(payload).catch((e) => {
      if (held.queued[0] !== head) return;
      held.inSlot = false;
      if (e && e.code === "writer_required") {
        const words = held.queued.map((one) => one.text).join("\n");
        held.queued = [];
        returnWords(held.id, words);
      } else {
        held.queued.shift();
        returnWords(held.id, head.text);
        syncSlot(held);
      }
      announce();
      failed(e);
    });
  } else if (held.queued.length === 0 && held.inSlot) {
    held.inSlot = false;
    mailbox({ session: held.id }).catch(() => {});
  }
}

export function send(text, prefix) {
  const body = String(text || "");
  if (!body.trim()) return;
  const held = state.session;
  if (!held) return;
  saveDraft(draftKey(held.id), "");
  const payload = { session: held.id, text: body, effort: held.effort || "auto" };
  if (prefix) payload.prefix = prefix;
  const running = held.busy;
  held.busy = true;
  if (running) {
    held.queued.push({ text: body, prefix: prefix || null });
    announce();
    syncSlot(held);
    return;
  }
  // The api skips the issuer of a round's opening words, so this page draws its own line.
  const mine = { type: "user", text: body };
  held.live.push(mine);
  announce();
  opening(payload).catch((e) => {
    held.live = held.live.filter((one) => one !== mine);
    held.busy = held.queued.length > 0;
    returnWords(held.id, body);
    announce();
    failed(e);
  });
}

// Server consumed the head from its mailbox slot; advance the queue and mirror the next head.
export function takeHead(held) {
  if (!held) return null;
  const opened = held.queued.shift();
  held.inSlot = false;
  syncSlot(held);
  return opened ? opened.text : null;
}

// `Alt+Up`: pop the newest queued message back into the top of the compose box.
export function takeBack() {
  const held = state.session;
  if (!held || !held.queued.length || held.under) return false;
  const taken = held.queued.pop();
  syncSlot(held);
  const box = at("say");
  if (box && taken) {
    prependText(box, taken.text);
    saveDraft(draftKey(held.id), value(box));
  }
  announce();
  return true;
}

// Another writer took over or the round ended unexpectedly: return unsent queued lines to the box.
export function yieldQueue(held) {
  if (!held || !held.queued.length) return;
  const words = held.queued.map((one) => one.text).join("\n");
  held.queued = [];
  held.inSlot = false;
  returnWords(held.id, words);
}

// Save the current compose box text into sessionStorage under the active session (or draft).
export function saveBoxDraft() {
  const box = at("say");
  if (!box) return;
  saveDraft(draftKey(state.active), value(box));
}

// Restore saved draft text into the compose box for the given session id (or null for draft).
export function restoreBoxDraft(sessionId) {
  const box = at("say");
  if (!box) return;
  setText(box, loadDraft(draftKey(sessionId)));
}

// Leaving a session: release the server slot and preserve any queued lines alongside the box draft.
export function leaveSession(held) {
  saveBoxDraft();
  if (!held) return;
  if (held.inSlot) {
    held.inSlot = false;
    mailbox({ session: held.id }).catch(() => {});
  }
  if (held.queued.length) {
    const words = held.queued.map((one) => one.text).join("\n");
    held.queued = [];
    const key = draftKey(held.id);
    const existing = loadDraft(key);
    saveDraft(key, existing ? existing + "\n" + words : words);
  }
}

// Before page reload/unload: fold any queued lines back into the stored draft so nothing typed is lost.
export function flushOnUnload() {
  const held = state.session;
  const box = at("say");
  const cur = box ? value(box) : "";
  const queued = held && held.queued.length ? held.queued.map((one) => one.text).join("\n") : "";
  const merged = cur && queued ? cur + "\n" + queued : cur || queued;
  saveDraft(draftKey(state.active), merged);
  if (held && held.inSlot) {
    held.inSlot = false;
    mailbox({ session: held.id }).catch(() => {});
  }
}
