// final: subagent draft operations (`submit` on one line, `read`/`write`/`edit` as cards).

import { callFailure, errPre, lineRow, pre } from "../tools.js";
import * as edit from "./edit.js";
import * as file from "./file.js";

export function label(c) {
  const op = String(c.args.type || "").trim();
  if (!op) return "Final";
  return "Final-" + op[0].toUpperCase() + op.slice(1);
}

export function note(c) {
  return String(c.args.type || "").trim();
}

export function line(c) {
  if (String(c.args.type || "").trim() !== "submit") return null;
  const box = document.createElement("div");
  box.className = "tool-group";
  box.append(lineRow("Submit", c.status, c.took, { error: callFailure(c) }));
  return box;
}

export function head(c) {
  const op = String(c.args.type || "").trim();
  if (op === "write") return file.head({ ...c, name: "write" });
  if (op === "edit") return edit.head({ ...c, name: "edit", status: "running", memo: null });
  return null;
}

export function tail(c) {
  const op = String(c.args.type || "").trim();
  if (op === "edit") return edit.tail({ ...c, name: "edit" });
  const err = callFailure(c);
  if (err) return errPre(err);
  return c.result.trim() ? pre(c.result) : null;
}
