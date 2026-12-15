// One tool call as the page shows it: the family table the terminal reads, one line or one framed card.

import { build, ref, text } from "../core/template.js";
import { elapsed, oneLine } from "../core/format.js";
import { cwd, state } from "../core/store.js";
import { block as paintBlock, paint as paintRow } from "./highlight.js";
import { memo as readMemo } from "./spans.js";
import * as file from "./tools/file.js";
import * as edit from "./tools/edit.js";
import * as grep from "./tools/grep.js";
import * as shell from "./tools/shell.js";
import * as search from "./tools/search.js";
import * as browser from "./tools/browser.js";
import * as inline from "./tools/inline.js";
import * as kairos from "./tools/kairos.js";
import * as mcp from "./tools/mcp.js";
import * as memo from "./tools/memo.js";
import * as context from "./tools/context.js";
import * as draft from "./tools/draft.js";

// A tool call as every renderer below reads it.
function call(name, args, intent, status, result, took, progress, memo, items) {
  const said = parsed(args);
  return {
    name: String(name || "tool"),
    args: said,
    raw: typeof args === "string" ? args : JSON.stringify(args || {}),
    intent: String(intent || ""),
    status: status || "running",
    result: result == null ? "" : String(result),
    took: Number(took) || 0,
    progress: String(progress || ""),
    memo: readMemo(memo),
    items: Array.isArray(items) ? items : [],
    cwd: cwd(),
  };
}

// A tool call's arguments as the page reads them: the object it stands for, or the text it arrived as.
export function parsed(raw) {
  if (!raw) return {};
  if (typeof raw === "object") return raw;
  try {
    return JSON.parse(raw);
  } catch {
    return { raw: String(raw) };
  }
}

// The one line the head says after the tool's name: the model's own word for the call, else the family's.
function headline(c) {
  if (c.intent.trim()) return oneLine(c.intent);
  const family = familyOf(c.name);
  return oneLine(family.note ? family.note(c) : genericNote(c));
}

// The one line this call would say, for a surface that draws no card of its own.
export function noteOf(name, args, intent) {
  return headline(call(name, args, intent, "running", "", 0, "", null));
}

// The first argument that names what the call is about, for a tool the page has never seen.
function genericNote(c) {
  for (const key of ["path", "command", "query", "name", "url", "text", "content", "type"]) {
    const said = c.args && c.args[key];
    if (typeof said === "string" && said.trim()) return said;
  }
  return "";
}

// Every name this page draws in its own shape; every other name takes the fallback.
const FAMILIES = {
  read: file,
  cd: file,
  write: file,
  edit,
  splice: edit,
  grep,
  shell,
  search,
  browser,
  skill: inline,
  todo: inline,
  alias: inline,
  task: inline,
  kairos,
  mcp,
  memo,
  context,
  final: draft,
};

// The family a name belongs to, or the fallback every other name takes.
function familyOf(name) {
  return FAMILIES[name] || FALLBACK;
}

// A name this page has never seen still has to be readable: the arguments and the answer, plain.
const FALLBACK = { note: genericNote, head: genericHead, tail: genericTail };

// Every argument as one flat block: `key: value` per line, a nested value laid out as JSON under its key.
function genericHead(c) {
  const pairs = Object.entries(c.args || {}).filter(([key]) => key !== "intent");
  if (!pairs.length) return null;
  const said = pairs
    .map(([key, value]) => key + ": " + (typeof value === "string" ? value : JSON.stringify(value, null, 2)))
    .join("\n");
  return pre(said);
}

function genericTail(c) {
  const err = callFailure(c);
  if (err) return errPre(err);
  return c.result.trim() ? pre(c.result) : null;
}

// Failure text collected from item outcomes, or the raw result when the call failed.
export function callFailure(c) {
  if (c.status !== "failed") return "";
  const errs = c.items
    .filter((item) => item && item.ok === false && typeof item.error === "string" && item.error.trim())
    .map((item) => item.error.trim());
  if (errs.length) return oneLine(errs.join("; "));
  return c.result.trim() ? oneLine(c.result) : "";
}

// One item's failure text when that item failed.
export function itemFailure(c, index) {
  const item = c.items[index] || null;
  if (!item || item.ok !== false || typeof item.error !== "string") return "";
  return oneLine(item.error.trim());
}

// Error block for failed tool results inside cards.
export function errPre(said) {
  const node = pre(said);
  node.classList.add("is-err");
  return node;
}

// Compact tree list rendered beneath a one-line tool row.
export function treeBox(entries) {
  const rows = [];
  entries.forEach((entry, at) => {
    const last = at + 1 === entries.length;
    rows.push({
      head: last ? "'-- " : "|-- ",
      headCls: "dim",
      text: entry.text || "",
      cls: entry.cls || "",
    });
    const children = Array.isArray(entry.children) ? entry.children : [];
    for (const child of children) {
      rows.push({
        head: last ? "    " : "|   ",
        headCls: "dim",
        text: child.text || "",
        cls: child.cls || "",
      });
    }
  });
  const box = lines(rows);
  box.classList.add("tool-tree");
  return box;
}

// Compact table for structured tool results (`memo`, `context`).
export function tableBox(headers, rows) {
  const wrap = document.createElement("div");
  wrap.className = "tool-table-wrap";
  const table = document.createElement("table");
  table.className = "tool-table";
  const thead = document.createElement("thead");
  const headRow = document.createElement("tr");
  for (const label of headers) {
    const th = document.createElement("th");
    th.textContent = label;
    headRow.append(th);
  }
  thead.append(headRow);
  const tbody = document.createElement("tbody");
  for (const cells of rows) {
    const tr = document.createElement("tr");
    for (const value of cells) {
      const td = document.createElement("td");
      td.textContent = value;
      tr.append(td);
    }
    tbody.append(tr);
  }
  table.append(thead, tbody);
  wrap.append(table);
  return wrap;
}

// A tool's own name, or the family's own word for it.
function labelOf(c) {
  const family = familyOf(c.name);
  return family.label ? family.label(c) : c.name;
}

// A `<pre>` holding one text node, so the highlight registry can address it whole.
export function pre(said) {
  const node = document.createElement("pre");
  node.className = "tool-pre";
  node.textContent = said;
  return node;
}

// Rows of a laid-out body: one `<div>` per row, each holding a head column and its text.
export function lines(rows) {
  const box = document.createElement("div");
  box.className = "tool-lines";

  for (const row of rows) {
    const node = document.createElement("div");
    node.className = "tool-row" + (row.cls ? " " + row.cls : "");
    if (row.head != null) {
      const head = document.createElement("span");
      head.className = "tool-row-head" + (row.headCls ? " " + row.headCls : "");
      head.textContent = row.head;
      node.append(head);
    }
    const body = document.createElement("span");
    body.className = "tool-row-body";
    say(body, row.text == null ? "" : String(row.text), row.mark);
    node.append(body);
    if (row.spans) {
      paintRow(body, row.spans.get(row.line));
    }
    box.append(node);
  }
  return box;
}

// One row's text, with the run a diff marked standing reversed.
function say(body, text, mark) {
  if (!mark || !(mark[1] > mark[0])) {
    body.textContent = text;
    return;
  }
  body.append(text.slice(0, mark[0]));
  const hit = document.createElement("span");
  hit.className = "tool-mark";
  hit.textContent = text.slice(mark[0], mark[1]);
  body.append(hit, text.slice(mark[1]));
}

// A body of many lines, colored by the coordinates of the source it came from.
export function painted(said, spans, first) {
  const node = pre(said);
  if (spans && spans.size) paintBlock(node, spans, first);
  return node;
}

// A part of a card: its label, the body that says it, and the copy that takes it whole.
function part(label, body, copy) {
  const node = build("tpl-tool-part");
  text(node, "label", label);
  ref(node, "out").append(body);
  node.dataset.copy = copy == null ? "" : String(copy);
  return node;
}

// Shared one-line tool row (`tpl-tool-line`) with optional badge, path, meta, and error spans.
export function lineRow(name, status, tookMs, { badge, path, title, error, text: plain, crossed, meta } = {}) {
  const node = build("tpl-tool-line");
  node.dataset.state = status;
  text(node, "name", name);
  text(node, "took", tookMs ? elapsed(tookMs) : "");
  const intent = ref(node, "intent");
  if (plain != null) {
    if (plain) intent.append(tagSpan(crossed ? "t-path t-done" : "t-path", plain, title || plain));
    if (meta) intent.append(tagSpan("t-meta", meta));
    if (error) intent.append(tagSpan("t-err", `(${error})`));
    return node;
  }
  if (badge) intent.append(tagSpan("t-badge", badge, badge));
  if (path) intent.append(tagSpan(crossed ? "t-path t-done" : "t-path", path, title || path));
  if (meta) intent.append(tagSpan("t-meta", meta));
  if (error) intent.append(tagSpan("t-err", `(${error})`));
  return node;
}

function tagSpan(cls, label, title) {
  const el = document.createElement("span");
  el.className = cls;
  el.textContent = label;
  if (title) el.title = title;
  return el;
}

// The head every card carries: the state, the tool's name, the one line it says, and the numbers beside it.
function head(node, c) {
  node.dataset.state = c.status;
  text(node, "name", labelOf(c));
  const intentNode = ref(node, "intent");
  const family = familyOf(c.name);
  const badge = family.badge ? family.badge(c) : "";
  if (badge) {
    intentNode.classList.add("has-badge");
    intentNode.replaceChildren(tagSpan("t-badge", badge, badge), tagSpan("t-path", headline(c) || c.progress));
  } else {
    intentNode.textContent = headline(c) || c.progress;
  }
  const meta = ref(node, "meta");
  for (const child of [...meta.children]) {
    if (!child.classList.contains("caret")) child.remove();
  }
  const took = c.took ? elapsed(c.took) : "";
  if (took) {
    const span = document.createElement("span");
    span.className = "took";
    span.textContent = took;
    meta.insertBefore(span, meta.firstChild);
  }
  const more = family.meta ? family.meta(c) : [];
  for (const word of more) {
    const span = document.createElement("span");
    span.className = "tool-count";
    span.textContent = word;
    meta.insertBefore(span, meta.firstChild);
  }
}

// One call as a card: the request above, the answer below, each part with its own copy.
export function card(c) {
  const family = familyOf(c.name);
  const node = build("tpl-tool");
  node.dataset.state = c.status;
  node.open = state.fold.tools;
  head(node, c);
  const body = ref(node, "detail");
  const asked = family.head ? family.head(c) : genericHead(c);
  if (asked) body.append(part("request", asked, c.raw));
  const answered = family.tail ? family.tail(c) : genericTail(c);
  if (answered) body.append(part("result", answered, c.result));
  if (!asked && !answered) node.remove();
  return node;
}

// The head alone, brought up to date on a call that is still running: the arguments arrive by the thousand, and
// laying the whole card again for each of them is a page's work each time.
export function restate(shape, name, intent, status, took, progress, memo) {
  const c = call(name, {}, intent, status, "", took, progress, memo);
  if (shape.classList.contains("tool-card")) head(shape, c);
  else text(shape, "intent", headline(c) || c.progress);
}

// The shape this call takes: the family's own line form when it has one, else its card.
export function view(name, args, intent, status, result, took, progress, memo, items) {
  const c = call(name, args, intent, status, result, took, progress, memo, items);
  const family = familyOf(c.name);
  const drawn = family.line ? family.line(c) : null;
  if (drawn) return drawn;
  return card(c);
}
