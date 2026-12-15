// context: call history rendered as one table per operation (`query` or `show`).

import { callFailure, errPre, pre, tableBox } from "../tools.js";

export const label = () => "Context";

export function note(c) {
  const op = String(c.args.type || "").trim();
  if (op === "show") return `show the content of ${listingOf(c.args.ids)}`;
  return `query ${listingOf(c.args.anchor)} in the scope of ${scalar(c.args.tool, "shell")}, top ${scalar(c.args.limit, "3")}, ${scalar(c.args.direction, "after")}`;
}

export function head() {
  return null;
}

export function tail(c) {
  const err = callFailure(c);
  if (err) return errPre(err);

  if (Array.isArray(c.memo)) {
    const op = String(c.args.type || "").trim();
    if (op === "show") {
      const rows = c.memo.map((row) => [
        listingOf(row && row.id),
        cellOf(row && row.request),
        cellOf(row && row.result),
      ]);
      return tableBox(["id", "request", "result"], rows);
    }
    const rows = c.memo.map((row) => [
      listingOf(row && row.id),
      listingOf(row && row.tool),
      row && row.ok ? "ok" : "failed",
      listingOf(row && row.summary),
    ]);
    return tableBox(["block", "tool", "status", "summary"], rows);
  }
  return c.result.trim() ? pre(c.result) : null;
}

function scalar(value, fallback) {
  if (value == null || value === "") return fallback;
  return String(value);
}

function listingOf(value) {
  if (Array.isArray(value)) return value.map(listingOf).join(", ");
  if (value == null) return "";
  return typeof value === "object" ? JSON.stringify(value) : String(value);
}

function cellOf(value) {
  if (value == null || value === "") return "(none)";
  return typeof value === "object" ? JSON.stringify(value) : String(value);
}
