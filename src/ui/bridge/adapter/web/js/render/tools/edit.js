// edit and splice: the text going and the text coming, laid as the diff rows the terminal draws.

import { plain as spansOf } from "../spans.js";
import { lines } from "../tools.js";

// The columns a line number takes, and the least the gutter is ever given.
const GUTTER_MIN = 3;

export const label = (c) => (c.name === "splice" ? "Splice" : "Edit");

// The file the call writes, for a head whose model wrote no intent.
export function note(c) {
  return String(c.args.path || "");
}

// The call as it arrives: the text going, then the text coming. A call that landed draws its answer instead.
export function head(c) {
  if (c.status !== "running" && c.memo) return null;
  const rows = c.name === "splice" ? streamingSplice(c) : streamingEdit(c);
  return rows.length ? lines(rows) : null;
}

// The answer: a splice's own segments, or the item around an edit's change.
export function tail(c) {
  if (!c.result.trim()) return null;
  const memo = c.memo || {};
  const rows = Array.isArray(memo.segments) ? segments(memo.segments) : excerptRows(c, memo);
  if (rows.length) return lines(rows);
  return lines(c.result.split("\n").map((said) => ({ text: said, cls: c.status === "failed" ? "err" : "" })));
}

// The call as it streams: an edit's two sides, a splice's one range after another.
function streamingEdit(c) {
  const out = [];
  const old = String(c.args.old || "");
  const next = String(c.args.new || "");
  if (old) pushText(out, "-", old);
  if (next) pushText(out, "+", next);
  return out;
}

function streamingSplice(c) {
  const edits = Array.isArray(c.args.edits) ? c.args.edits : [];
  const out = [];
  edits.forEach((item, at) => {
    if (at > 0) out.push({ text: "…", cls: "seam" });
    if (item && typeof item.new === "string") pushText(out, "+", item.new);
  });
  return out;
}

// Text that arrived whole: every line signed, without a number.
function pushText(out, sign, text) {
  for (const said of text.split("\n")) out.push(diffRow(sign, null, said, null, 0));
}

// A splice's memo: one segment per edit, drawn top to bottom by the line each names.
function segments(list) {
  const ordered = [...list].sort((a, b) => (Number(a.fromLine) || 0) - (Number(b.fromLine) || 0));
  const width = gutterWidth(ordered);
  const rows = [];
  ordered.forEach((seg, at) => {
    if (at > 0) rows.push({ text: "…", cls: "seam" });
    const spans = spansOf(seg);
    for (const line of side(seg.before)) rows.push(contextRow(line, width, spans));
    for (const line of side({ lines: seg.old })) rows.push(diffRow("-", line.at, line.text, null, width));
    if (typeof seg.error === "string" && seg.error) rows.push({ text: seg.error, cls: "err" });
    for (const line of side({ lines: seg.new })) rows.push(diffRow("+", line.at, line.text, null, width));
    for (const line of side(seg.after)) rows.push(contextRow(line, width, spans));
  });
  return rows;
}

// An edit's memo: the item around the change, with the text that went and the text that stands there now.
function excerptRows(c, memo) {
  const excerpt = memo.excerpt;
  if (!excerpt) return [];
  const gap = Array.isArray(excerpt.gap) ? excerpt.gap : [];
  const said = Array.isArray(excerpt.lines) ? excerpt.lines : [];
  const pairs = gap.map((line, at) => ({ at: Number(line), text: String(said[at] ?? "") }));
  const at = Number(memo.atLine) || Number(excerpt.from) || 1;
  const old = String(c.args.old || "");
  const next = String(c.args.new || "");
  const gone = old ? old.split("\n").length : 0;
  const width = gutterWidth([{ fromLine: at, atLine: at + gone }]);
  const spans = spansOf(excerpt);
  const rows = [];
  const above = [];
  const below = [];
  for (const line of pairs) {
    if (line.at < at) above.push(line);
    else if (line.at >= at + gone) below.push(line);
  }
  for (const line of above) rows.push(contextRow(line, width, spans));
  const removed = old ? old.split("\n") : [];
  const added = next ? next.split("\n") : [];
  const paired = removed.length === added.length;
  removed.forEach((text, i) => {
    const span = paired ? changedSpan(text, added[i]) : null;
    rows.push(diffRow("-", at + i, text, span ? span.old : null, width));
  });
  added.forEach((text, i) => {
    const span = paired ? changedSpan(removed[i], text) : null;
    rows.push(diffRow("+", at + i, text, span ? span.next : null, width));
  });
  for (const line of below) rows.push(contextRow(line, width, spans));
  if (!rows.length) rows.push({ text: "(no changes)", cls: "dim" });
  return rows;
}

// One side of a memo run, as `{at, text}` rows.
function side(run) {
  if (!run || !Array.isArray(run.lines)) return [];
  return run.lines
    .filter((one) => Array.isArray(one) && one.length >= 2)
    .map(([line, text]) => ({ at: Number(line), text: String(text) }));
}

// The columns the widest line number of a group takes.
function gutterWidth(segs) {
  const seen = segs.flatMap((seg) => [
    Number(seg.fromLine) || 0,
    Number(seg.atLine) || 0,
    ...(Array.isArray(seg.old) ? seg.old.map((one) => Number(one[0]) || 0) : []),
    ...(Array.isArray(seg.new) ? seg.new.map((one) => Number(one[0]) || 0) : []),
  ]);
  return String(Math.max(...seen, 0)).length;
}

// The sign and the number, right-aligned together, then the bar.
function gutter(sign, at, width) {
  const room = Math.max(width, GUTTER_MIN) + 1;
  const said = at == null ? sign : sign + String(at);
  return said.padStart(room, " ") + "|";
}

// One unchanged line of the item: its own place, and the text painted by its coordinates.
function contextRow(line, width, spans) {
  const row = { head: gutter(" ", line.at, width), headCls: "dim", text: line.text };
  if (spans && spans.has(line.at)) {
    row.spans = spans;
    row.line = line.at;
  }
  return row;
}

// One diff row: the sign and the number, then the text, its changed run standing over the rest.
function diffRow(sign, at, text, span, width) {
  return {
    head: gutter(sign, at, width),
    headCls: sign === "-" ? "del" : "add",
    text,
    cls: sign === "-" ? "del" : "add",
    mark: span,
  };
}

// The run one line has before and after its common prefix and suffix, in UTF-16 units.
function changedSpan(old, next) {
  if (old === next) return null;
  const a = [...old];
  const b = [...next];
  let pre = 0;
  while (pre < a.length && pre < b.length && a[pre] === b[pre]) pre += 1;
  let suf = 0;
  while (suf < a.length - pre && suf < b.length - pre && a[a.length - 1 - suf] === b[b.length - 1 - suf]) suf += 1;
  const edges = (said, chars) => said.slice(0, chars).length;
  return {
    old: [edges(old, pre), edges(old, a.length - suf)],
    next: [edges(next, pre), edges(next, b.length - suf)],
  };
}
