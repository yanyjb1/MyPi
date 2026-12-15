// kairos: a card per started task, one line or tree per inquiry, and a result card for `result`.

import { build, ref, text } from "../../core/template.js";
import { elapsed, oneLine } from "../../core/format.js";
import { state } from "../../core/store.js";
import { block as paintBlock } from "../highlight.js";
import { memo as readMemo, plain as spansOf } from "../spans.js";
import { callFailure, errPre, itemFailure, lineRow, lines, pre, treeBox } from "../tools.js";

export const label = () => "Kairos";

export function note(c) {
  const op = String(c.args.type || "").trim();
  if (op === "result") return `result of ${String(c.args.id || "")}`;
  return op;
}

export function head() {
  return null;
}

export function tail(c) {
  const err = callFailure(c);
  if (err) return errPre(err);
  return c.result.trim() ? pre(c.result) : null;
}

export function line(c) {
  const op = String(c.args.type || "").trim();
  if (op === "result") return null;
  if (op === "now" || op === "after" || op === "every") return taskCards(c, op);

  const box = document.createElement("div");
  box.className = "tool-group";
  const err = callFailure(c);

  if (op === "list") {
    box.append(lineRow("Kairos-Inquiry", c.status, c.took, { badge: "list", error: err }));
    const entries = Array.isArray(c.memo) ? c.memo : [];
    if (entries.length) {
      box.append(
        treeBox(
          entries.map((row) => ({
            text: `${row.id || ""} ${row.kind || ""} ${row.state || ""} ${row.bytes ?? 0}B`.trim(),
          })),
        ),
      );
    }
    return box;
  }

  if (op === "status") {
    box.append(lineRow("Kairos-Inquiry:", c.status, c.took, { text: formatStatus(c.memo), error: err }));
    return box;
  }

  const id = String(c.args.id || "");
  const noteText = c.status === "done" ? `${id} canceled` : id;
  box.append(lineRow("Kairos-Rescind:", c.status, c.took, { text: noteText, error: err }));
  return box;
}

function taskCards(c, op) {
  const tasks = Array.isArray(c.args.tasks) ? c.args.tasks : [];
  const box = document.createElement("div");
  box.className = "tool-group";
  if (!tasks.length) {
    box.append(lineRow("Kairos", c.status, c.took, { badge: op, error: callFailure(c) }));
    return box;
  }

  const receipts = Array.isArray(c.memo) ? c.memo : [];
  tasks.forEach((item, index) => {
    const one = c.items[index];
    const status = one && typeof one.ok === "boolean" ? (one.ok ? "done" : "failed") : c.status;
    const cardNode = build("tpl-tool");
    cardNode.dataset.state = status;
    cardNode.open = state.fold.tools;
    text(cardNode, "name", "Kairos");
    const intentText = index === 0 && c.intent.trim() ? oneLine(c.intent) : op;
    text(cardNode, "intent", intentText);
    const meta = ref(cardNode, "meta");
    for (const child of [...meta.children]) {
      if (!child.classList.contains("caret")) child.remove();
    }
    if (index === 0 && c.took) {
      const span = document.createElement("span");
      span.className = "took";
      span.textContent = elapsed(c.took);
      meta.insertBefore(span, meta.firstChild);
    }

    const body = ref(cardNode, "detail");
    const content = String((item && item.content) || "");
    const isCmd = !item || !item.kind || item.kind === "command";
    const receipt = receipts[index] && typeof receipts[index] === "object" ? receipts[index] : null;
    if (content.trim()) {
      const cmdNode = pre((isCmd ? "$ " : "") + content);
      if (isCmd && receipt && receipt.memo) {
        const spans = shiftSpans(spansOf(readMemo(receipt.memo)), 2);
        if (spans.size) paintBlock(cmdNode, spans, 1);
      }
      body.append(partNode("request", cmdNode, content));
    }

    const tailNode = receiptNode(item, op, receipt, c, index);
    if (tailNode) body.append(partNode("result", tailNode, receipt ? JSON.stringify(receipt) : c.result));

    box.append(cardNode);
  });
  return box;
}

function receiptNode(item, op, receipt, c, index) {
  if (receipt && typeof receipt.id === "string" && receipt.id) {
    const parts = [`→ ${receipt.id}`, (item && item.kind) || "command"];
    if (op !== "now" && receipt.at) parts.push(String(receipt.at));
    if (item && item.timeout) parts.push(`timeout ${item.timeout}`);
    return lines([{ text: parts.join(" "), cls: "path" }]);
  }
  const err = itemFailure(c, index) || (c.items.length === 0 ? callFailure(c) : "");
  return err ? errPre(err) : null;
}

function partNode(labelText, contentNode, copyText) {
  const node = build("tpl-tool-part");
  text(node, "label", labelText);
  ref(node, "out").append(contentNode);
  node.dataset.copy = copyText == null ? "" : String(copyText);
  return node;
}

function formatStatus(details) {
  if (!details || typeof details !== "object") return "";
  let out = `${details.id || ""} => ${details.state || ""}`;
  for (const [key, suffix] of [
    ["exit", ""],
    ["duration", "s"],
    ["bytes", " bytes"],
    ["remaining", ""],
    ["skipped", ""],
  ]) {
    if (typeof details[key] === "number" && details[key] > 0) {
      out += `, ${key} ${details[key]}${suffix}`;
    }
  }
  if (details.truncated) out += ", truncated";
  if (details.next) out += `, next ${details.next}`;
  return out;
}

function shiftSpans(spans, by) {
  const out = new Map();
  for (const [lineNo, edges] of spans) {
    out.set(lineNo, lineNo === 1 ? edges.map(([from, to, ink]) => [from + by, to + by, ink]) : edges);
  }
  return out;
}
