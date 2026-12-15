// The backend's spans painted through the browser's highlight registry, so a colored text adds no node.

// The name each ink stands under; a sheet decides what that name looks like.
const INKS = {
  comment: "syn-comment",
  keyword: "syn-keyword",
  function: "syn-function",
  string: "syn-string",
  number: "syn-number",
  type: "syn-type",
  operator: "syn-operator",
  punctuation: "syn-punctuation",
  variable: "syn-variable",
};

// A browser without the registry shows every block plain, and nothing here is a fallback.
function supported() {
  return Boolean(globalThis.CSS && CSS.highlights && globalThis.Highlight);
}

// How many ranges may pile up before the registry is walked for the nodes that left the page.
const SWEEP_AT = 4096;

// The ranges each painted node put into the registry, so a repaint takes its own back.
const woven = new WeakMap();

// The one text node a painted element holds; anything else is left plain rather than guessed at.
function only(node) {
  const first = node && node.firstChild;
  if (!first || first.nodeType !== 3 || first.nextSibling) return null;
  return first;
}

// Everything this node put in, taken back out.
function take(node) {
  waiting.delete(node);
  const was = woven.get(node);
  if (!was) return;
  woven.delete(node);
  for (const { range, name } of was) {
    const held = CSS.highlights.get(name);
    if (held) held.delete(range);
  }
}

// A node thrown away by a redraw never asks for its ranges, and a registry full of those draws nothing.
function sweep() {
  for (const held of CSS.highlights.values()) {
    for (const range of [...held]) {
      if (!range.startContainer.isConnected) held.delete(range);
    }
  }
}

// The registry a node's own ranges join.
function register(node, ranges) {
  const made = [];
  for (const { from, to, ink } of ranges) {
    if (!(to > from)) continue;
    const name = INKS[ink];
    if (!name) continue;
    let held = CSS.highlights.get(name);
    if (!held) {
      held = new Highlight();
      CSS.highlights.set(name, held);
    }
    const range = new Range();
    try {
      range.setStart(node.firstChild, from);
      range.setEnd(node.firstChild, to);
    } catch {
      continue;
    }
    held.add(range);
    made.push({ range, name });
  }
  if (made.length) {
    woven.set(node, made);
    grown += made.length;
  }
}

// Where each line of a text starts, the last entry standing for the end of the text.
function starts(source) {
  const out = [0];
  for (let at = 0; at < source.length; at += 1) {
    if (source[at] === "\n") out.push(at + 1);
  }
  return out;
}

// One span of a line, held inside the line it belongs to.
function clip(from, to, ink, begin, end) {
  const start = Math.max(begin, Math.min(begin + (Number(from) || 0), end));
  const stop = Math.max(begin, Math.min(begin + (Number(to) || 0), end));
  return stop > start ? { from: start, to: stop, ink } : null;
}

// A node is colored whole: one line's own edges, or a table of lines from the line it opens on.
function rangesOf(node, recipe) {
  const source = node.textContent;
  if (recipe.rows) {
    const ranges = [];
    for (const [from, to, ink] of recipe.rows) {
      const range = clip(from, to, ink, 0, source.length);
      if (range) ranges.push(range);
    }
    return ranges;
  }
  const opens = starts(source);
  const ranges = [];
  for (const [line, rows] of recipe.table) {
    const at = line - recipe.first;
    if (at < 0 || at >= opens.length) continue;
    const begin = opens[at];
    const end = at + 1 < opens.length ? opens[at + 1] - 1 : source.length;
    for (const [from, to, ink] of rows) {
      const range = clip(from, to, ink, begin, end);
      if (range) ranges.push(range);
    }
  }
  return ranges;
}

// The paints held until their node reaches the page, and the frame that lands them.
const waiting = new Map();
let queued = false;
// How many ranges were made since the last sweep: the sweep walks every color of the page, so it rides rarely.
let grown = 0;

// A range made on a node the page has not taken yet is never drawn, so every paint waits for the frame after the append.
// Keep retrying a few frames if the node is still being mounted instead of dropping it on the first miss.
function defer(node, recipe) {
  take(node);
  if (!supported() || !only(node)) return;
  waiting.set(node, { recipe, tries: 0 });
  if (queued) return;
  queued = true;
  requestAnimationFrame(land);
}

function land() {
  queued = false;
  const retry = [];
  for (const [node, entry] of waiting) {
    waiting.delete(node);
    if (node.isConnected) {
      const box = node.closest("details");
      if (box && !box.open) {
        box.addEventListener("toggle", () => {
          if (box.open && node.isConnected) {
            take(node);
            register(node, rangesOf(node, entry.recipe));
          }
        });
      } else {
        register(node, rangesOf(node, entry.recipe));
      }
    } else if (entry.tries < 10) {
      entry.tries += 1;
      retry.push([node, entry]);
    }
  }
  for (const [node, entry] of retry) waiting.set(node, entry);
  if (waiting.size && !queued) {
    queued = true;
    requestAnimationFrame(land);
  }
  if (grown > SWEEP_AT) {
    grown = 0;
    sweep();
  }
}

// One node whose whole text is one line: its UTF-16 edges stand as written.
export function paint(node, rows) {
  if (!rows || !rows.length) return take(node);
  defer(node, { rows });
}

// One node whose text is many lines: `table` is by line, and `first` is the 1-based line it opens on.
export function block(node, table, first) {
  if (!table || !table.size) return take(node);
  defer(node, { table, first });
}
