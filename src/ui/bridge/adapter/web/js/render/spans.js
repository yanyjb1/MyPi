// A block's memo as the backend writes it, read once for every shape a tool answers with.

// The memo a row carries, read; nothing when it carries none.
export function memo(raw) {
  if (!raw) return null;
  if (typeof raw === "object") return raw;
  try {
    return JSON.parse(String(raw));
  } catch {
    return null;
  }
}

// One list of `[line, from, to, ink]`, gathered by its line.
export function table(list) {
  const out = new Map();
  for (const entry of Array.isArray(list) ? list : []) {
    if (!Array.isArray(entry) || entry.length < 4) continue;
    const [line, from, to, ink] = entry;
    if (!Number.isFinite(line) || typeof ink !== "string") continue;
    const rows = out.get(line);
    if (rows) rows.push([from, to, ink]);
    else out.set(line, [[from, to, ink]]);
  }
  return out;
}

// The one list a value holds itself: `{"spans": [...]}`, or the list alone.
export function plain(value) {
  if (!value) return new Map();
  if (Array.isArray(value)) return table(value);
  return table(value.spans);
}

// Every file's list, by path.
export function byPath(value) {
  const out = new Map();
  const list = value && value.spans;
  if (!Array.isArray(list)) return out;
  for (const one of list) {
    if (!one || typeof one.path !== "string") continue;
    const held = out.get(one.path) || new Map();
    for (const [line, rows] of table(one.spans)) {
      const there = held.get(line);
      held.set(line, there ? there.concat(rows) : rows);
    }
    out.set(one.path, held);
  }
  return out;
}

// The list of the file a path names: the memo holds absolute paths, the answer the model's own spelling.
export function file(map, path) {
  const said = String(path || "");
  const found = map.get(said);
  if (found) return found;
  for (const [held, rows] of map) {
    if (held.endsWith(said) || said.endsWith(held)) return rows;
  }
  return null;
}
