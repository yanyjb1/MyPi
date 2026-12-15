// memo: markdown view for written and shown notes, tables for `history` and `list`.

import { body as markdownBody } from "../markdown.js";
import { callFailure, errPre, pre, tableBox } from "../tools.js";

export const label = () => "Memo";

export function note(c) {
  const op = String(c.args.type || "").trim();
  const name = String(c.args.name || "").trim();
  const scope = String(c.args.scope || "current").trim();
  if (op === "show" || op === "history") return `${op} ${name} ${scope}`.trim();
  if (op === "list") return `list ${scope}`.trim();
  return `${op} -> ${name}`.trim();
}

export function head(c) {
  const op = String(c.args.type || "").trim();
  if (op !== "add" && op !== "mod") return null;
  const content = String(c.args.content || "");
  return content.trim() ? markdownBox(content) : null;
}

export function tail(c) {
  const err = callFailure(c);
  if (err) return errPre(err);

  const op = String(c.args.type || "").trim();
  if (op === "show") {
    const content = c.memo && typeof c.memo.content === "string" ? c.memo.content : "";
    if (content.trim()) return markdownBox(content);
    return c.result.trim() ? pre(c.result) : null;
  }
  if ((op === "history" || op === "list") && Array.isArray(c.memo)) {
    if (op === "history") {
      const rows = c.memo.map((row) => [String((row && row.ts) || ""), String((row && row.content) || "")]);
      return tableBox(["time", "content"], rows);
    }
    const rows = c.memo.map((name) => [typeof name === "string" ? name : String(name || "")]);
    return tableBox(["name"], rows);
  }
  if (op === "history" || op === "list") {
    return c.result.trim() ? pre(c.result) : null;
  }
  return null;
}

function markdownBox(source) {
  const node = document.createElement("div");
  node.className = "tool-md";
  node.innerHTML = markdownBody(source);
  return node;
}
