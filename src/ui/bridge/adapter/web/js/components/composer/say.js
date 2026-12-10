// The composer's text: what the box holds, and the word the cursor sits in. A file is one chip, never edited, and
// its own text names the path it stands for.

import { at } from "../../core/template.js";

export function token(value, label) {
  const chip = document.createElement("span");
  chip.className = "chip-token";
  chip.setAttribute("contenteditable", "false");
  chip.dataset.kind = "file";
  chip.dataset.value = value;
  chip.textContent = label;
  return chip;
}

// The box's whole text, chips spelled as their own path.
export function value(box) {
  let out = "";
  const walk = (node) => {
    for (const kid of node.childNodes) {
      if (kid.nodeType === Node.TEXT_NODE) out += kid.textContent;
      else if (kid.classList && kid.classList.contains("chip-token")) {
        out += kid.dataset.value || kid.textContent;
      } else if (kid.nodeName === "BR") out += "\n";
      else if (kid.nodeName === "DIV") {
        if (out && !out.endsWith("\n")) out += "\n";
        walk(kid);
      } else walk(kid);
    }
  };
  walk(box);
  return out;
}

export function empty(box) {
  box.textContent = "";
}

// Everything before the cursor, as one string: the command line and the word both read it.
export function before(box) {
  const picked = window.getSelection();
  if (!picked || !picked.rangeCount) return "";
  const range = picked.getRangeAt(0);
  if (!box.contains(range.startContainer)) return "";
  const whole = document.createRange();
  whole.selectNodeContents(box);
  whole.setEnd(range.startContainer, range.startOffset);
  return whole.toString();
}

// The word the cursor sits in, as typed, and where it starts inside the box's text.
export function word(box) {
  const said = before(box);
  const start = /\S*$/.exec(said)[0].length;
  return { text: said.slice(said.length - start), at: said.length - start };
}

// Replace the word the cursor sits in with one node: a chip for a file, plain text for anything else.
export function replace(box, span, node, tail) {
  const picked = window.getSelection();
  if (!picked || !picked.rangeCount) return;
  const range = picked.getRangeAt(0);
  const said = before(box);
  if (said.length < span.at + span.text.length) return;
  const tailRange = document.createRange();
  tailRange.selectNodeContents(box);
  tailRange.setEnd(range.startContainer, range.startOffset);
  moveBack(tailRange, span.text.length);
  const gone = document.createRange();
  gone.setStart(tailRange.endContainer, tailRange.endOffset);
  gone.setEnd(range.startContainer, range.startOffset);
  gone.deleteContents();
  gone.insertNode(node);
  const spot = document.createRange();
  if (tail) {
    const after = document.createTextNode(tail);
    node.parentNode.insertBefore(after, node.nextSibling);
    spot.setStartAfter(after);
  } else if (node.nodeType === Node.TEXT_NODE) {
    spot.setStart(node, node.length);
  } else {
    spot.setStartAfter(node);
  }
  spot.collapse(true);
  picked.removeAllRanges();
  picked.addRange(spot);
}

// Walk a range's end back by a number of characters inside the same node run.
function moveBack(range, count) {
  let left = count;
  const node = range.endContainer;
  if (node.nodeType === Node.TEXT_NODE) {
    range.setEnd(node, Math.max(0, range.endOffset - left));
    return;
  }
  let at = range.endOffset;
  while (left > 0 && at > 0) {
    at -= 1;
    const kid = node.childNodes[at];
    const size = kid.textContent.length;
    if (size <= left) {
      left -= size;
    } else {
      range.setEnd(kid, size - left);
      return;
    }
  }
  range.setEnd(node, at);
}

// Screen X of a character offset before the current caret, so a popover aligns with the word it completes.
export function caretLeft(box, charOffset) {
  const picked = window.getSelection();
  if (!picked || !picked.rangeCount) return null;
  const cur = picked.getRangeAt(0);
  if (!box.contains(cur.startContainer)) return null;
  const said = before(box);
  const back = Math.max(0, said.length - charOffset);
  const spot = document.createRange();
  spot.selectNodeContents(box);
  spot.setEnd(cur.startContainer, cur.startOffset);
  if (back > 0) moveBack(spot, back);
  spot.collapse(false);
  const rect = spot.getBoundingClientRect();
  if (rect && (rect.width || rect.height || rect.left)) return rect.left;
  // Collapsed ranges at a node boundary or text-node end can yield a zero rect; measure the preceding character or node instead.
  let endNode = spot.endContainer;
  let endOffset = spot.endOffset;
  if (endNode.nodeType !== Node.TEXT_NODE && endOffset > 0) {
    const prev = endNode.childNodes[endOffset - 1];
    if (prev && prev.nodeType === Node.TEXT_NODE) {
      endNode = prev;
      endOffset = prev.length;
    } else if (prev && prev.getBoundingClientRect) {
      const prevRect = prev.getBoundingClientRect();
      if (prevRect.width || prevRect.height || prevRect.right) return prevRect.right;
    }
  }
  if (endNode.nodeType === Node.TEXT_NODE && endOffset > 0) {
    const charRange = document.createRange();
    charRange.setStart(endNode, endOffset - 1);
    charRange.setEnd(endNode, endOffset);
    const charRect = charRange.getBoundingClientRect();
    if (charRect && (charRect.width || charRect.height || charRect.right)) return charRect.right;
  }
  const boxRect = box.getBoundingClientRect();
  return boxRect.left + (parseFloat(getComputedStyle(box).paddingLeft) || 0);
}

// Replace a file chip with its full path minus the last character, leaving the caret at the end.
export function unwrapChip(chip) {
  const raw = chip.dataset.value || chip.textContent || "";
  const textNode = document.createTextNode(raw.slice(0, -1));
  chip.replaceWith(textNode);
  const picked = window.getSelection();
  if (!picked) return;
  const spot = document.createRange();
  spot.setStart(textNode, textNode.length);
  spot.collapse(true);
  picked.removeAllRanges();
  picked.addRange(spot);
}

export function setText(box, text) {
  box.textContent = text || "";
}

export function prependText(box, text) {
  const said = String(text || "");
  if (!said) return;
  const cur = value(box);
  box.textContent = cur ? said + "\n" + cur : said;
  const picked = window.getSelection();
  if (!picked) return;
  const spot = document.createRange();
  spot.selectNodeContents(box);
  spot.collapse(false);
  picked.removeAllRanges();
  picked.addRange(spot);
}

export { at };
