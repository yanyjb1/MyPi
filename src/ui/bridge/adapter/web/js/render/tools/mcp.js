// mcp: a server/tool tree for `list`, and a card for `call`.

import { callFailure, errPre, itemFailure, lineRow, lines, pre, treeBox } from "../tools.js";

export const label = () => "MCP";

export function note(c) {
  const calls = Array.isArray(c.args.calls) ? c.args.calls : [];
  if (calls.length === 1) return targetOf(calls[0]);
  return String(c.args.type || "call");
}

export function line(c) {
  if (String(c.args.type || "").trim() !== "list") return null;
  const box = document.createElement("div");
  box.className = "tool-group";
  box.append(lineRow("MCP", c.status, c.took, { badge: "list", error: callFailure(c) }));

  const entries = Array.isArray(c.memo) ? c.memo : [];
  if (entries.length) {
    const rows = entries.map((entry) => {
      if (entry && typeof entry.error === "string" && entry.error) {
        return {
          text: String(entry.server || ""),
          children: [{ text: `(error: ${entry.error})`, cls: "err" }],
        };
      }
      const tools = Array.isArray(entry && entry.tools) ? entry.tools : [];
      return {
        text: String((entry && entry.server) || ""),
        children: tools.map((tool) => {
          const req = Array.isArray(tool.required) && tool.required.length ? ` [required: ${tool.required.join(", ")}]` : "";
          return { text: `${tool.name || ""} : ${tool.description || ""}${req}` };
        }),
      };
    });
    box.append(treeBox(rows));
  }
  return box;
}

export function head(c) {
  if (c.status !== "running") return null;
  const calls = Array.isArray(c.args.calls) ? c.args.calls : [];
  if (calls.length <= 1) return null;
  return lines(calls.map((item) => ({ head: "MCP ", headCls: "dim", text: targetOf(item) })));
}

export function tail(c) {
  const calls = Array.isArray(c.args.calls) ? c.args.calls : [];
  if (c.items.length <= 1) {
    const err = callFailure(c);
    if (err) return errPre(err);
    return c.result.trim() ? pre(c.result) : null;
  }

  const bodies = splitBodies(c.result);
  const box = document.createElement("div");
  box.className = "tool-group";
  calls.forEach((item, index) => {
    const one = c.items[index];
    const err = itemFailure(c, index);
    const status = one && typeof one.ok === "boolean" ? (one.ok ? "done" : "failed") : c.status;
    box.append(lineRow("MCP:", status, 0, { text: targetOf(item), error: err }));
    if (!err && bodies[index] && bodies[index].trim()) {
      box.append(pre(bodies[index]));
    }
  });
  return box;
}

function targetOf(item) {
  if (!item || typeof item !== "object") return "call";
  let argsText = "{}";
  if (item.args != null) {
    if (typeof item.args === "string") {
      try {
        argsText = JSON.stringify(JSON.parse(item.args));
      } catch {
        argsText = item.args;
      }
    } else {
      argsText = JSON.stringify(item.args);
    }
  }
  return `call ${item.server || ""} ${item.tool || ""} ${argsText}`;
}

function splitBodies(text) {
  const chunks = [];
  for (const line of String(text || "").split("\n")) {
    if (line.startsWith("==> ")) chunks.push([]);
    else if (chunks.length) chunks[chunks.length - 1].push(line);
    else chunks.push([line]);
  }
  return chunks.map((chunk) => chunk.join("\n"));
}
