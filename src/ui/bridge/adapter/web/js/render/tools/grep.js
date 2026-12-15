// grep: the query and its counts beside the name, and the answer's own rows below it, colored per file.

import { byPath, file as fileSpans, memo as readMemo } from "../spans.js";
import { lines } from "../tools.js";

// The gap between a row's columns and its text.
const GAP = "  ";

// What the head says beside the call's name: the query, then the answer's own counts.
export function meta(c) {
  const out = [];
  const query = String(c.args.query || "").trim();
  if (query) out.push(JSON.stringify(query));
  out.push(...counts(c.result));
  return out;
}

// The query, for a call whose model wrote no intent.
export function note(c) {
  return String(c.args.query || "");
}

export const label = () => "Grep";

// The call itself says nothing: the answer is the whole of what a grep has to show.
export function head() {
  return null;
}

// The answer's rows, each painted from the coordinates of the file it sits in.
export function tail(c) {
  const rows = laid(c.result, readMemo(c.memo));
  return rows.length ? lines(rows) : null;
}

// The counts the answer's head line carries, in the order it wrote them.
function counts(text) {
  const head = text.split("\n", 1)[0] || "";
  if (!head.startsWith('grep "')) return [];
  const at = head.lastIndexOf('": ');
  if (at < 0) return [];
  return head
    .slice(at + 3)
    .split(", ")
    .filter((word) => word !== "literal" && word !== "regex")
    .slice(0, 4);
}

// Every row of the answer but its head, in the order the answer printed them.
function laid(text, memo) {
  const table = byPath(memo);
  let current = null;
  let next = null;
  let head = true;
  const out = [];
  for (const line of text.split("\n")) {
    if (!line.trim()) continue;
    if (head) {
      head = false;
      if (line.startsWith('grep "')) continue;
    }
    const held = fileOf(line, table);
    if (held) {
      current = held;
      next = null;
    }
    const parts = barred(line);
    const at = parts ? (lineNumber(parts.head) ?? next) : null;
    if (at != null) next = at + 1;
    out.push(row(line, parts, current, at));
  }
  return out;
}

// The file a block's own header names: a path the memo holds, spelled the way the answer spells it.
function fileOf(line, table) {
  const head = line.split(":", 1)[0] || "";
  if (head.startsWith(" ") || !head.includes("/")) return null;
  return fileSpans(table, head);
}

const ROW_RULES = [
  { test: (line) => ["[type] ", "[module] ", "[x-ray] ", "[hits] "].some((p) => line.startsWith(p)), cls: "title" },
  {
    test: (line, trimmed) =>
      trimmed.startsWith("[scope]") ||
      trimmed.startsWith("[downshifted ") ||
      line.startsWith("[+") ||
      line.startsWith("DOWNSHIFTED"),
    cls: "warn",
  },
  { test: (_, trimmed) => trimmed.startsWith("["), cls: "dim" },
  { test: (line) => line.startsWith("==> ") || isFileHeader(line), cls: "path" },
  { test: (_, trimmed) => trimmed.startsWith("in: "), cls: "dim" },
];

// One row, colored by what it holds.
function row(line, parts, spans, at) {
  const trimmed = line.trimStart();
  const hit = ROW_RULES.find((rule) => rule.test(line, trimmed));
  if (hit && !trimmed.startsWith("in: ") && !(isFileHeader(line) && (parts || split(line)))) {
    return { cls: hit.cls, text: line };
  }
  if (trimmed.startsWith("in: ")) return { cls: "dim", text: line };
  if (parts) return columns(parts.head + "|" + GAP, parts.body, spans, at);
  const spaced = split(line);
  if (spaced) return columns(spaced.head + GAP, spaced.body, spans, at, namesFile(spaced.head) ? "path" : "dim");
  if (hit) return { cls: hit.cls, text: line };
  return { text: line };
}

// A source row: the gutter of line numbers before its bar, and the line itself after it.
function barred(line) {
  const at = line.indexOf("|");
  if (at < 0) return null;
  const head = line.slice(0, at);
  if (!/^[ 0-9.]*$/.test(head)) return null;
  const body = line.slice(at + 1);
  if (!head.trim()) return { head, body };
  if (head.endsWith(" ")) return { head: head.slice(0, -1), body: body.startsWith(" ") ? body.slice(1) : body };
  return { head, body };
}

// A file header line: `path` or `path:line` at column 0, with a file extension.
function isFileHeader(line) {
  if (!line || /^[\s]/.test(line) || line.includes(" ")) return false;
  const cut = line.lastIndexOf(":");
  if (cut >= 0) {
    const num = line.slice(cut + 1);
    return /^[0-9]+$/.test(num) && namesFile(line.slice(0, cut));
  }
  return namesFile(line);
}

// Whether a column names a file: its last segment carries an extension.
function namesFile(head) {
  const name = head.split(/[/\\]/).pop() || head;
  const at = name.lastIndexOf(".");
  return at > 0 && at < name.length - 1;
}

// The file line a hit row's gutter names, taken from the last run of digits it holds.
function lineNumber(head) {
  const found = /([0-9]+)(?!.*[0-9])/.exec(head);
  return found ? Number(found[1]) : null;
}

// An indented row in two columns: a path and its signature, a span and its signature, a file and its count.
function split(line) {
  const indent = line.length - line.trimStart().length;
  if (!indent) return null;
  const rest = line.slice(indent);
  const at = rest.indexOf(GAP);
  if (at < 0) return null;
  const head = rest.slice(0, at);
  const span = [...head].every((ch) => ch === "." || /[0-9]/.test(ch));
  if (!span && !namesFile(head)) return null;
  return { head: line.slice(0, indent + head.length), body: rest.slice(at).trimStart() };
}

// The columns before a row's text, then the text in its own colors.
function columns(head, body, spans, at, headCls) {
  const out = { head, text: body, headCls: headCls || "dim" };
  if (body && spans && at != null && spans.has(at)) {
    out.spans = spans;
    out.line = at;
  }
  return out;
}
