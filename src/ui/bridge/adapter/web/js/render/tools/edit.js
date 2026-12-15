// edit and splice: the text going and the text coming, laid as the diff rows the terminal draws.

import { plain as spansOf } from "../spans.js";
import { lines } from "../tools.js";

// The columns a line number takes, and the least the gutter is ever given.
const GUTTER_MIN = 3;

const ERROR = "!ERROR:";
const WARN = "!WARN";

export const label = (c) => (c.name === "splice" ? "Splice" : "Edit");

// Error / warning counts beside the card's name.
export function meta(c) {
  const found = notices(c.result);
  const errs = found.filter((one) => one.error).length;
  const warns = found.filter((one) => !one.error).length;
  const out = [];
  if (errs) out.push(errs === 1 ? "1 error" : `${errs} errors`);
  if (warns) out.push(warns === 1 ? "1 warn" : `${warns} warns`);
  return out;
}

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

// The answer: a splice's own segments with VS Code-style diagnostic peeks, or the item around an edit's change.
export function tail(c) {
  if (!c.result.trim()) return null;
  const memo = c.memo || {};
  if (Array.isArray(memo.segments)) {
    return buildSpliceView(memo.segments, c.result);
  }
  const rows = excerptRows(c, memo);
  if (rows.length) return lines(rows);
  if (c.status === "failed") {
    const box = document.createElement("div");
    box.className = "splice-view";
    const kind = label(c);
    for (const notice of notices(c.result)) {
      box.append(peekCard(notice.error ? "error" : "warn", notice.error ? `${kind} failed` : `${kind} warning`, "", notice.said));
    }
    if (!box.childElementCount) box.append(peekCard("error", `${kind} failed`, "", c.result.trim()));
    return box;
  }
  return lines(plainRows(c.result));
}

// The call as it streams: batched `{old, new}` edits or legacy single `{old, new}`.
function streamingEdit(c) {
  const out = [];
  if (Array.isArray(c.args.edits)) {
    c.args.edits.forEach((item, at) => {
      if (at > 0) out.push({ text: "…", cls: "seam" });
      if (item && typeof item.old === "string" && item.old) pushText(out, "-", item.old);
      if (item && typeof item.new === "string") pushText(out, "+", item.new);
    });
    return out;
  }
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

// A splice's memo: each edit segment as its own block, with a Peek diagnostic card when a segment fails or warns.
function buildSpliceView(list, resultText) {
  const ordered = [...list].sort((a, b) => (Number(a.fromLine) || 0) - (Number(b.fromLine) || 0));
  const width = gutterWidth(ordered);
  const box = document.createElement("div");
  box.className = "splice-view";

  for (const notice of notices(resultText).filter((one) => !one.error)) {
    box.append(peekCard("warn", "Splice warning", "", notice.said));
  }

  ordered.forEach((seg, at) => {
    if (at > 0) {
      const seam = document.createElement("div");
      seam.className = "splice-seam";
      seam.textContent = "…";
      box.append(seam);
    }

    const segRows = [];
    const spans = spansOf(seg);
    for (const line of side(seg.before)) segRows.push(contextRow(line, width, spans));
    for (const line of side({ lines: seg.old })) segRows.push(diffRow("-", line.at, line.text, null, width));
    for (const line of side({ lines: seg.new })) segRows.push(diffRow("+", line.at, line.text, null, width));
    for (const line of side(seg.after)) segRows.push(contextRow(line, width, spans));

    const hasErr = typeof seg.error === "string" && seg.error.trim();
    const isRejected = seg.state === "rejected";
    if (hasErr || isRejected) {
      const group = document.createElement("div");
      group.className = "splice-seg is-error";
      if (segRows.length) group.append(lines(segRows));
      const editNum = seg.edit != null ? `Edit #${Number(seg.edit) + 1}` : "";
      const lineNum = seg.fromLine ? `L${seg.fromLine}` : "";
      const loc = [editNum, lineNum].filter(Boolean).join(" · ");
      group.append(
        peekCard("error", "Edit could not be applied", loc, hasErr ? seg.error.trim() : "Segment rejected"),
      );
      box.append(group);
    } else if (segRows.length) {
      box.append(lines(segRows));
    }
  });

  return box;
}

function peekCard(level, title, loc, message) {
  const card = document.createElement("div");
  card.className = level === "warn" ? "vsc-peek is-warn" : "vsc-peek";

  const head = document.createElement("div");
  head.className = "vsc-peek-head";

  const badge = document.createElement("span");
  badge.className = level === "warn" ? "vsc-peek-badge is-warn" : "vsc-peek-badge";
  badge.textContent = level === "warn" ? "Warn" : "Error";

  const labelEl = document.createElement("span");
  labelEl.textContent = title;

  head.append(badge, labelEl);
  if (loc) {
    const locEl = document.createElement("span");
    locEl.className = "vsc-peek-loc";
    locEl.textContent = loc;
    head.append(locEl);
  }

  const msg = document.createElement("div");
  msg.className = "vsc-peek-msg";
  msg.textContent = message;

  card.append(head, msg);
  return card;
}

// Every notice the answer marked itself: `!ERROR:` or `!WARN`, and the words it opens with.
function notices(resultText) {
  const out = [];
  for (const raw of String(resultText || "").split("\n")) {
    const line = raw.trim();
    if (line.startsWith(ERROR)) out.push({ error: true, said: line.slice(ERROR.length).trim() });
    else if (line.startsWith(WARN)) out.push({ error: false, said: line.slice(WARN.length).trim() });
  }
  return out;
}

// An answer's lines, each marker stood down to the words it opens with.
function plainRows(resultText) {
  return String(resultText || "")
    .split("\n")
    .filter((raw) => raw.trim())
    .map((raw) => {
      const [notice] = notices(raw.trim());
      if (!notice) return { text: raw.trim(), cls: "" };
      return { text: notice.said, cls: notice.error ? "err" : "warn" };
    });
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
