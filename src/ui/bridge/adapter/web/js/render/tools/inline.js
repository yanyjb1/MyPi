// Compact one-line and tree tool forms: skill, todo, alias, and task.

import { oneLine } from "../../core/format.js";
import { callFailure, itemFailure, lineRow, treeBox } from "../tools.js";
import { relativize } from "./file.js";

export function line(c) {
  switch (c.name) {
    case "skill":
      return skillLine(c);
    case "todo":
      return todoLine(c);
    case "alias":
      return aliasLine(c);
    case "task":
      return taskLine(c);
    default:
      return null;
  }
}

function skillLine(c) {
  const box = document.createElement("div");
  box.className = "tool-group";
  const name = oneLine(String(c.args.name || "").trim());
  box.append(
    lineRow(name ? "Skill:" : "Skill", c.status, c.took, {
      path: name,
      error: callFailure(c),
    }),
  );
  return box;
}

function todoLine(c) {
  const box = document.createElement("div");
  box.className = "tool-group";
  const op = String(c.args.type || "").trim();
  const done = c.args.done !== false;
  const word = op === "tick" && !done ? "untick" : op;
  const items = c.memo && Array.isArray(c.memo.items) ? c.memo.items : null;

  let path = "";
  let crossed = false;
  if (op === "tick" && Array.isArray(c.args.ids) && c.args.ids.length) {
    const ids = c.args.ids.map((v) => Number(v)).filter((n) => Number.isFinite(n) && n > 0);
    if (ids.length) {
      path = ids.join(", ");
      if (items) {
        const texts = ids
          .map((id) => items[id - 1] && items[id - 1].text)
          .filter((t) => typeof t === "string" && t.trim());
        if (texts.length) {
          path += ": " + texts.join("; ");
          crossed = done;
        }
      }
    }
  }

  let meta = "";
  if (items) {
    const total = items.length;
    const finished = items.filter((item) => item && item.done).length;
    if (op === "set") meta = total === 0 ? "cleared" : `· ${total} items`;
    else meta = `· ${finished}/${total}`;
  }

  box.append(
    lineRow("Todo", c.status, c.took, {
      badge: word,
      path,
      crossed,
      meta,
      error: callFailure(c),
    }),
  );
  return box;
}

function aliasLine(c) {
  const box = document.createElement("div");
  box.className = "tool-group";
  const op = String(c.args.type || "").trim();

  if (op === "add" || op === "del") {
    const add = op === "add";
    const list = Array.isArray(c.args[add ? "aliases" : "names"]) ? c.args[add ? "aliases" : "names"] : [];
    if (!list.length) {
      box.append(lineRow("Alias", c.status, c.took, { error: callFailure(c) }));
      return box;
    }
    list.forEach((item, index) => {
      const err = itemFailure(c, index);
      const status = err ? "failed" : itemStatus(c, index);
      const text = add
        ? `${item && item.name ? item.name : ""} => ${item && item.command ? item.command : ""}`
        : `del ${typeof item === "string" ? item : ""}`;
      box.append(lineRow("Alias:", status, index === 0 ? c.took : 0, { text, error: err }));
    });
    return box;
  }

  box.append(lineRow("Alias", c.status, c.took, { badge: op || "list", error: callFailure(c) }));
  const entries = Array.isArray(c.memo) ? c.memo : [];
  const rows = entries.length
    ? entries.map((e) => ({
        text: e && e.command ? `${e.name || ""} => ${e.command}` : String((e && e.name) || ""),
      }))
    : c.status !== "failed" && c.result.trim()
      ? c.result
          .split("\n")
          .filter((l) => l.trim())
          .map((l) => ({ text: l }))
      : [];
  if (rows.length) box.append(treeBox(rows));
  return box;
}

function taskLine(c) {
  const box = document.createElement("div");
  box.className = "tool-group";
  const tasks = Array.isArray(c.args.tasks) ? c.args.tasks : [];
  if (!tasks.length) {
    box.append(lineRow("Task", c.status, c.took, { error: callFailure(c) }));
    return box;
  }
  tasks.forEach((item, index) => {
    const raw = String((item && item.template) || "");
    const template = raw.includes("/") ? relativize(c.cwd, raw) : raw;
    const parts = [`template -> ${template}`];
    if (item && item.model != null && String(item.model).trim()) parts.push(`model ${item.model}`);
    if (item && item.maxToolCalls != null) parts.push(`toolbudget ${item.maxToolCalls}`);
    const err = itemFailure(c, index);
    const status = err ? "failed" : itemStatus(c, index);
    box.append(lineRow("Task:", status, index === 0 ? c.took : 0, { text: parts.join(", "), error: err }));

    const treeRows = taskChildren(item, c.cwd);
    if (treeRows.length) box.append(treeBox(treeRows));
  });
  return box;
}

function taskChildren(item, cwd) {
  if (!item || typeof item !== "object") return [];
  const landed = typeof item.cwd === "string" && item.cwd.trim() ? item.cwd.trim() : "";
  let varsObj = item.vars;
  if (typeof varsObj === "string") {
    try {
      varsObj = JSON.parse(varsObj);
    } catch {
      varsObj = null;
    }
  }
  const vars = varsObj && typeof varsObj === "object" && !Array.isArray(varsObj) ? Object.entries(varsObj) : [];
  const out = [];
  if (landed) out.push({ text: `cwd ${relativize(cwd, landed)}` });
  if (vars.length) {
    out.push({
      text: "vars",
      children: vars.map(([k, v]) => ({ text: `${k}=${v == null ? "" : String(v)}` })),
    });
  }
  return out;
}

function itemStatus(c, index) {
  const one = c.items[index];
  if (one && typeof one.ok === "boolean") return one.ok ? "done" : "failed";
  return c.status;
}
