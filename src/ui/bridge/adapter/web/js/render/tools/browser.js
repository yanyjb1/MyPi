// browser: one-line rows for actions and screenshot, a drawer-opening card for read, and a syntax-painted card for eval.

import { formatBytes, oneLine, stripProto } from "../../core/format.js";
import { showPage } from "../../../panels/webpage/webpage.js";
import { memo as readMemo, plain as spansOf } from "../spans.js";
import { card, lineRow, painted, pre } from "../tools.js";

export const label = () => "Browser";

export function badge(c) {
  const op = String(c.args.type || "").trim();
  return op === "eval" || op === "read" ? op : "";
}

export function note(c) {
  const op = String(c.args.type || "").trim();
  const target = String(c.args.target || "").trim();
  const value = String(c.args.value || "").trim();
  if (op === "eval") return [target, firstLine(value) || "eval"].filter(Boolean).join(" ");
  if (op === "read") {
    const isDom = /^dom|raw$/i.test(value);
    const displayTarget = target ? stripProto(target) : "current tab";
    return isDom ? `${displayTarget} ${value}` : displayTarget;
  }
  return [op, target || value].filter(Boolean).join(" ");
}

export function meta(c) {
  const op = String(c.args.type || "").trim();
  if (op === "read") {
    const value = String(c.args.value || "").trim();
    if (/^dom|raw$/i.test(value)) return [];
    const parsed = splitReadResult(c.result);
    return parsed.status ? [parsed.status] : [];
  }
  return [];
}

// `eval` uses the standard card; `read` uses a card that opens the Webpage drawer when markdown is ready; actions stay on one line.
export function line(c) {
  const op = String(c.args.type || "").trim();
  if (op === "eval") return null;
  if (op === "read") return buildReadCard(c);

  const box = document.createElement("div");
  box.className = "tool-group";
  box.append(buildRow(c, op));
  return box;
}

export function head(c) {
  if (String(c.args.type || "").trim() !== "eval") return null;
  const script = String(c.args.value || "");
  if (!script.trim()) return null;
  return painted(script, spansOf(readMemo(c.memo)), 1);
}

export function tail(c) {
  const op = String(c.args.type || "").trim();
  if (op !== "eval" && op !== "read") return null;
  return c.result.trim() ? pre(c.result) : null;
}

function buildRow(c, op) {
  const target = String(c.args.target || "").trim();
  const value = String(c.args.value || "").trim();
  const err = c.status === "failed" && c.result.trim() ? oneLine(c.result) : "";

  if (op === "screenshot") {
    const info = err ? null : parseScreenshot(c.result);
    const path = err ? target : [target, info ? info.label : ""].filter(Boolean).join(" ");
    const title = err ? target : [target, info && info.path].filter(Boolean).join(" ") || path;
    return lineRow("Browser:", c.status, c.took, { badge: "screenshot", path, title, error: err });
  }

  const summary = actionSummary(op, target, value);
  return lineRow("Browser:", c.status, c.took, {
    badge: op || "browser",
    path: summary ? summary.text : "",
    title: summary ? summary.title : "",
    error: err,
  });
}

function buildReadCard(c) {
  const node = card(c);
  const target = String(c.args.target || "").trim();
  const value = String(c.args.value || "").trim();
  if (/^dom|raw$/i.test(value)) return node;

  const parsed = splitReadResult(c.result);
  if (parsed.markdown && c.status !== "failed") {
    node.open = false;
    node.querySelector("summary.tool-head").addEventListener("click", (ev) => {
      ev.preventDefault();
      showPage({ url: target, status: parsed.status, warn: parsed.warn, markdown: parsed.markdown });
    });
    // Keep "expand all" from opening a card whose content lives in the drawer.
    node.addEventListener("toggle", () => {
      if (node.open) node.open = false;
    });
  }
  return node;
}

function actionSummary(op, target, value) {
  if (op === "open") {
    const clean = target ? stripProto(target) : "blank tab";
    return { text: clean, title: target };
  }
  if (op === "scroll") {
    const px = value || "600";
    return { text: `${px}px`, title: `${px}px` };
  }
  const full = [target, value ? oneLine(value) : ""].filter(Boolean).join(" ");
  return full ? { text: full, title: full } : null;
}

function splitReadResult(raw) {
  const text = String(raw || "").trim();
  if (!text) return { status: "", warn: false, markdown: "" };
  const idx = text.indexOf("\n");
  const first = (idx >= 0 ? text.slice(0, idx) : text).trim();
  if (first.startsWith("page:")) {
    const status = first.slice(5).trim();
    const warn = /timeout/i.test(status);
    const markdown = idx >= 0 ? text.slice(idx + 1).trimStart() : "";
    return { status, warn, markdown };
  }
  return { status: "", warn: false, markdown: text };
}

function parseScreenshot(raw) {
  const line = oneLine(raw);
  if (!line) return null;
  const match = line.match(/^screenshot:\s*(\d+)\s*bytes\s*->\s*(.+)$/i);
  if (!match) return { label: line, path: "" };
  const bytes = Number(match[1]) || 0;
  const path = match[2].trim();
  return { label: `${formatBytes(bytes)} -> ${path}`, path };
}

function firstLine(said) {
  return oneLine(String(said || "").split("\n", 1)[0]);
}
