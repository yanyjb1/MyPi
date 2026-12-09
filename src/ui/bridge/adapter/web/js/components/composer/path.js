// The popover over the composer: the candidates one word offers, and what picking one writes back into the field.

import { at, build, clear, text } from "../../core/template.js";
import { caretLeft, replace, token, word } from "./say.js";
import { directory, offer } from "./offer.js";

const menu = () => at("complete-menu");

let items = [];
let picked = 0;
let spot = null;
let target = null;
let timer = 0;

export function isOpen() {
  return !menu().hidden;
}

export function close() {
  menu().hidden = true;
  items = [];
  picked = 0;
  spot = null;
  target = null;
}

// The word the cursor sits in, of the field that has it: the composer's own, or the directory's.
function here(field) {
  if (!field || field.id !== "cwd") return word(at("say"));
  const box = at("cwd");
  const edge = box.selectionStart == null ? box.value.length : box.selectionStart;
  return { text: box.value.slice(0, edge), at: 0 };
}

export async function refresh(field) {
  clearTimeout(timer);
  target = field && field.id === "cwd" ? "cwd" : "say";
  const found = here(field);
  if (!found) {
    close();
    return;
  }
  let shown;
  try {
    shown = target === "cwd" ? await directory(found.text) : await offer();
  } catch (e) {
    // A directory this machine will not list is said where the list would have stood.
    spot = found;
    items = [];
    picked = 0;
    render(e instanceof Error ? e.message : String(e));
    return;
  }
  // A word one candidate already spells is done: the popup closes so the next Enter is the line's own.
  if (!shown.length || leaf(shown, found.text)) {
    close();
    return;
  }
  items = shown;
  spot = found;
  picked = 0;
  render();
}

// Whether the word is finished: one candidate spells it, or a directory's own `/` ends it.
function leaf(shown, typed) {
  const want = typed.replace(/^\//, "").trimEnd();
  return shown.some((item) => item.insert.trimEnd().replace(/^\//, "") === want);
}

function measureInputText(input, text) {
  const ctx = measureInputText.ctx || (measureInputText.ctx = document.createElement("canvas").getContext("2d"));
  if (!ctx) return 0;
  const style = getComputedStyle(input);
  ctx.font = style.font || `${style.fontSize} ${style.fontFamily}`;
  return ctx.measureText(text).width;
}

function positionMenu() {
  const box = menu();
  const deck = at("deck");
  if (!deck) return;
  const deckRect = deck.getBoundingClientRect();
  const maxLeft = Math.max(0, deckRect.width - box.offsetWidth);

  if (target === "cwd") {
    const cwdBox = at("cwd");
    if (!cwdBox) {
      box.style.bottom = "";
      box.style.left = "0px";
      return;
    }
    const cwdRect = cwdBox.getBoundingClientRect();
    box.style.bottom = Math.max(0, deckRect.bottom - cwdRect.top + 6) + "px";
    const slash = spot ? spot.text.lastIndexOf("/") : -1;
    const prefix = slash >= 0 ? spot.text.slice(0, slash + 1) : "";
    const padLeft = parseFloat(getComputedStyle(cwdBox).paddingLeft) || 0;
    const textOffset = prefix ? Math.max(0, measureInputText(cwdBox, prefix) - cwdBox.scrollLeft) : 0;
    const rawLeft = cwdRect.left - deckRect.left + padLeft + textOffset - 8;
    box.style.left = Math.max(0, Math.min(rawLeft, maxLeft)) + "px";
    return;
  }

  box.style.bottom = "";
  if (target !== "say" || !spot) {
    box.style.left = "0px";
    return;
  }
  const sayBox = at("say");
  const isCommand = items.some((item) => item.kind === "command");
  const slash = !isCommand ? spot.text.lastIndexOf("/") : -1;
  const anchor = slash >= 0 ? spot.at + slash + 1 : spot.at;
  const x = caretLeft(sayBox, anchor);
  if (x === null) {
    box.style.left = "0px";
    return;
  }
  const rawLeft = x - deckRect.left - 8;
  box.style.left = Math.max(0, Math.min(rawLeft, maxLeft)) + "px";
}

// The list is drawn as it stands; the highlight is the only thing a key moves.
function render(reason) {
  const box = clear(menu());
  if (reason) {
    const item = build("tpl-menu-item");
    text(item, "name", reason);
    item.querySelector('[data-ref="detail"]').remove();
    box.append(item);
    menu().hidden = false;
    positionMenu();
    return;
  }
  let activeNode = null;
  items.forEach((item, index) => {
    const node = build("tpl-menu-item");
    node.dataset.on = index === picked ? "1" : "0";
    text(node, "name", item.name);
    if (item.detail) text(node, "detail", item.detail);
    else node.querySelector('[data-ref="detail"]').remove();
    node.addEventListener("mousedown", (e) => {
      e.preventDefault();
      picked = index;
      accept();
    });
    box.append(node);
    if (index === picked) activeNode = node;
  });
  menu().hidden = false;
  positionMenu();
  if (activeNode) activeNode.scrollIntoView({ block: "nearest" });
}

export function move(delta) {
  if (!items.length) return;
  picked = Math.min(Math.max(picked + delta, 0), items.length - 1);
  render();
}

// The picked item lands in the field, replacing the word the cursor sits in.
export function accept() {
  const item = items[picked];
  if (!item) return;
  if (target === "cwd") {
    const box = at("cwd");
    box.value = item.insert;
    box.setSelectionRange(item.insert.length, item.insert.length);
    close();
    if (item.dir) refresh(box);
    return;
  }
  const box = at("say");
  // A file is one chip without trailing space; directories and commands keep the caret ready for the next segment.
  if (item.kind === "path" && !item.dir) {
    replace(box, spot, token(item.insert, item.name), "");
    close();
    return;
  }
  replace(box, spot, document.createTextNode(item.insert), "");
  close();
  if ((item.kind === "path" && item.dir) || (item.kind === "command" && item.insert.endsWith(" "))) {
    refresh(box);
  }
}

// Typing again asks again, but not on every keystroke.
export function complete(field) {
  clearTimeout(timer);
  timer = setTimeout(() => refresh(field), 120);
}

export { replace };
