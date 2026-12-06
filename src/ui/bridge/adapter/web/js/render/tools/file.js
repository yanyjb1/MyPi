// read, cd and write: one quiet line per path, and the numbered preview of a text a write carries.

import { build, ref, text } from "../../core/template.js";
import { elapsed } from "../../core/format.js";
import { lines, painted } from "../tools.js";
import { memo as readMemo, plain as spansOf } from "../spans.js";

// The one line the family takes: a read names every path it read, a cd names where it landed.
export function line(c) {
  if (c.name === "write") return null;
  const box = document.createElement("div");
  box.className = "tool-group";
  if (c.name === "cd") {
    box.append(row("Cd", c, landed(c)));
    return box;
  }
  const files = Array.isArray(c.args.files) ? c.args.files : [];
  if (!files.length) box.append(row("Read", c, ""));
  files.forEach((item, at) => {
    box.append(row("Read:", c, describeRead(c.cwd, item), failure(c, at)));
  });
  return box;
}

// One row of a line form: the state's dot, the tool's name, and what the row says.
function row(name, c, said, why) {
  const node = build("tpl-tool-line");
  node.dataset.state = why ? "failed" : c.status;
  text(node, "name", name);
  const took = c.took ? elapsed(c.took) : "";
  text(node, "took", took);
  const intent = ref(node, "intent");
  if (typeof said === "string") {
    intent.textContent = why ? `${said} (${why})` : said;
    return node;
  }
  const path = document.createElement("span");
  path.className = "t-path";
  path.textContent = said.path;
  path.title = said.path;
  intent.append(path);
  if (said.badge) {
    const badge = document.createElement("span");
    badge.className = "t-badge";
    badge.textContent = said.badge;
    badge.title = said.badge;
    intent.append(badge);
  }
  if (why) {
    const err = document.createElement("span");
    err.className = "t-err";
    err.textContent = `(${why})`;
    intent.append(err);
  }
  return node;
}

// Where a cd landed: the result's own memo carries the directory it moved to.
function landed(c) {
  const path = c.memo && typeof c.memo.path === "string" ? c.memo.path : String(c.args.path || "");
  if (!path.trim()) return "";
  const from = c.memo && typeof c.memo.from === "string" ? c.memo.from : c.cwd;
  return relativize(from, path);
}

// What one item's answer said went wrong, on the row of the path it names.
function failure(c, index) {
  const item = c.items[index] || null;
  if (!item || item.ok !== false || typeof item.error !== "string") return "";
  const said = item.error.replace(/^file not found: .*$/, "file not found").trim();
  return said.replace(/\s+/g, " ");
}

// Clean path + non-intrusive mode badge for `:!item` and `:!skeleton`.
function describeRead(cwd, item) {
  const raw = String(item.path || "");
  const cut = raw.lastIndexOf(":!");
  const mode = cut >= 0 ? raw.slice(cut + 2) : "";
  if (mode === "item") {
    const wanted = String(item.start || "").trim();
    return {
      path: relativize(cwd, raw.slice(0, cut)),
      badge: wanted ? `item: ${wanted}` : "item",
    };
  }
  if (mode === "skeleton") {
    return {
      path: relativize(cwd, raw.slice(0, cut)) + spanOf(item),
      badge: "skeleton",
    };
  }
  return {
    path: relativize(cwd, raw) + spanOf(item),
    badge: "",
  };
}

function spanOf(item) {
  const start = Number(item.start) || 0;
  const limit = Number(item.limit) || 0;
  if (!start && !limit) return "";
  const first = start || 1;
  return limit ? `:${first}-${first + limit - 1}` : `:${first}`;
}

// A path as this page spells it: below the session's own directory, or as it stands.
export function relativize(base, path) {
  const said = slashed(path);
  const root = slashed(base).replace(/\/+$/, "");
  if (!root) return said;
  if (said === root) return ".";
  if (said.startsWith(root + "/")) return "./" + said.slice(root.length + 1);
  return said;
}

// A path in this page's own spelling: forward slashes, whatever the machine writes.
function slashed(path) {
  return String(path || "").replace(/\\/g, "/");
}

// The call a write carries: the text going, numbered by its own line, colored by the memo the write answered.
export function head(c) {
  if (c.name !== "write") return null;
  const content = String(c.args.content || "");
  if (!content.trim()) return null;
  const colored = spansOf(readMemo(c.memo));
  const source = content.replace(/\t/g, "   ").split("\n");
  const width = String(source.length).length;
  const rows = source.map((said, at) => ({
    head: String(at + 1).padStart(width) + " ",
    headCls: "dim",
    text: said,
    spans: colored,
    line: at + 1,
  }));
  return lines(rows);
}

// The answer a write left: the verdict it printed, whole.
export function tail(c) {
  return c.result.trim() ? painted(c.result, null, 1) : null;
}

// What the call itself says beside its name: how much text it carries.
export function meta(c) {
  const content = String(c.args.content || "");
  return content ? [`${content.split("\n").length} lines`] : [];
}

// The path a file tool names, for the head of a call whose model wrote no intent.
export function note(c) {
  const said = String(c.args.path || "");
  if (said.trim()) return relativize(c.cwd, said);
  const files = Array.isArray(c.args.files) ? c.args.files : [];
  return files.map((item) => relativize(c.cwd, String(item.path || ""))).join(", ");
}

export const label = (c) => (c.name === "cd" ? "Cd" : c.name === "write" ? "Write" : "Read");
