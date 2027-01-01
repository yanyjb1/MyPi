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

// The call as it streams: batched `{old, new}` edits.
function streamingEdit(c) {
  const out = [];
  if (!Array.isArray(c.args.edits)) return out;
  c.args.edits.forEach((item, at) => {
    if (at > 0) out.push({ text: "…", cls: "seam" });
    if (item && typeof item.old === "string" && item.old) pushText(out, "-", item.old);
    if (item && typeof item.new === "string") pushText(out, "+", item.new);
  });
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

  // Connected is the default: insert a seam only when old-file line numbers actually skip.
  let prevOld = null;
  const pushRow = (rows, row, oldAt) => {
    if (oldAt != null) {
      if (prevOld != null && oldAt > prevOld + 1) rows.push({ text: "…", cls: "seam" });
      prevOld = oldAt;
    }
    rows.push(row);
  };
  const appendSeam = () => {
    const seam = document.createElement("div");
    seam.className = "splice-seam";
    seam.textContent = "…";
    box.append(seam);
  };

  ordered.forEach((seg, at) => {
    const segRows = [];
    const spans = spansOf(seg);
    for (const line of side(seg.before)) pushRow(segRows, contextRow(line, width, spans), line.at);
    for (const line of side({ lines: seg.old })) pushRow(segRows, diffRow("-", line.at, line.text, null, width), line.at);
    for (const line of side({ lines: seg.new })) pushRow(segRows, diffRow("+", line.at, line.text, null, width), null);
    for (const line of side(seg.after)) pushRow(segRows, contextRow(line, width, spans), line.at);

    if (at > 0 && !segRows.length) appendSeam();

    const hasErr = typeof seg.error === "string" && seg.error.trim();
    const isRejected = seg.state === "rejected";
    if (hasErr || isRejected) {
      if (segRows.length && segRows[0].cls === "seam") {
        segRows.shift();
        appendSeam();
      }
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
