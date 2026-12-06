// browser: one-line rows for actions, screenshot and read (opening the Webpage drawer), plus a syntax-painted card for eval.

import { build, ref, text } from "../../core/template.js";
import { state } from "../../core/store.js";
import { elapsed } from "../../core/format.js";
import { showPage } from "../../../panels/webpage/webpage.js";
import { memo as readMemo, plain as spansOf } from "../spans.js";
import { painted, part, pre } from "../tools.js";

export const label = () => "Browser";

export function note(c) {
  const op = String(c.args.type || "").trim();
  const target = String(c.args.target || "").trim();
  const value = String(c.args.value || "").trim();
  if (op === "eval") return firstLine(value) || "eval";
  return [op, target || value].filter(Boolean).join(" ");
}

export function meta(c) {
  const op = String(c.args.type || "").trim();
  if (op !== "eval") return [];
  const out = ["eval"];
  if (String(c.args.target || "").trim() === "main") out.push("main");
  return out;
}

// `eval` and `read` use the card head with type badges (`read` opens the Webpage drawer); actions stay on one line.
export function line(c) {
  const op = String(c.args.type || "").trim();
  if (op === "eval") return buildEvalCard(c);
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
  const spans = spansOf(readMemo(c.memo));
  return painted(script, spans, 1);
}

export function tail(c) {
  if (String(c.args.type || "").trim() !== "eval") return null;
  return c.result.trim() ? pre(c.result) : null;
}

function buildRow(c, op) {
  const node = build("tpl-tool-line");
  node.dataset.state = c.status;
  text(node, "name", "Browser:");
  text(node, "took", c.took ? elapsed(c.took) : "");

  const intent = ref(node, "intent");
  const target = String(c.args.target || "").trim();
  const value = String(c.args.value || "").trim();

  if (op === "screenshot") {
    return fillScreenshotRow(node, intent, c, target);
  }

  intent.append(badge(op || "browser"));
  const summary = actionSummary(op, target, value);
  if (summary) {
    intent.append(pathSpan(summary.text, summary.title));
  }
  if (c.status === "failed" && c.result.trim()) {
    intent.append(errSpan(oneLine(c.result)));
  }
  return node;
}

function buildCardShell(c, badges, summaryText, titleText, metaTags) {
  const node = build("tpl-tool");
  node.dataset.state = c.status;
  text(node, "name", "Browser");

  const intentNode = ref(node, "intent");
  intentNode.classList.add("has-badge");
  for (const b of badges) intentNode.append(badge(b));
  if (summaryText) intentNode.append(pathSpan(summaryText, titleText));

  const metaNode = ref(node, "meta");
  for (const word of metaTags) {
    const span = document.createElement("span");
    span.className = "tool-count";
    span.textContent = word;
    metaNode.insertBefore(span, metaNode.lastElementChild);
  }
  if (c.took) {
    const took = document.createElement("span");
    took.className = "took";
    took.textContent = elapsed(c.took);
    metaNode.insertBefore(took, metaNode.lastElementChild);
  }
  return node;
}

function buildEvalCard(c) {
  const target = String(c.args.target || "").trim();
  const script = String(c.args.value || "");
  const codeHead = firstLine(script);
  const paramText = [target, codeHead].filter(Boolean).join(" ");
  const node = buildCardShell(c, ["eval"], paramText, paramText, []);
  node.open = state.fold.tools;

  const detail = ref(node, "detail");
  if (script.trim()) {
    detail.append(part("request", painted(script, spansOf(readMemo(c.memo)), 1), c.raw));
  }
  if (c.result.trim()) {
    detail.append(part("result", pre(c.result), c.result));
  }
  return node;
}

function buildReadCard(c) {
  const target = String(c.args.target || "").trim();
  const value = String(c.args.value || "").trim();
  const isDom = /^dom|raw$/i.test(value);
  const displayTarget = target ? target.replace(/^https?:\/\//i, "") : "current tab";
  const paramText = isDom ? `${displayTarget} ${value}` : displayTarget;
  const fullTitle = [target || "current tab", isDom ? value : ""].filter(Boolean).join(" ");
  const parsed = isDom ? { status: "", warn: false, markdown: "" } : splitReadResult(c.result);

  const metaTags = parsed.status ? [parsed.status] : [];
  const node = buildCardShell(c, ["read"], paramText, fullTitle, metaTags);

  if (parsed.markdown && c.status !== "failed") {
    const summary = node.querySelector("summary.tool-head");
    summary.addEventListener("click", (ev) => {
      ev.preventDefault();
      showPage({
        url: target,
        status: parsed.status,
        warn: parsed.warn,
        markdown: parsed.markdown,
      });
    });
    // Keep "expand all" from opening an empty card when the content lives in the drawer.
    node.addEventListener("toggle", () => {
      if (node.open) node.open = false;
    });
    return node;
  }

  node.open = state.fold.tools;
  if (c.result.trim()) {
    ref(node, "detail").append(part("result", pre(c.result), c.result));
  }
  return node;
}

function fillScreenshotRow(node, intent, c, target) {
  intent.append(badge("screenshot"));

  if (c.status === "failed" && c.result.trim()) {
    if (target) intent.append(pathSpan(target, target));
    intent.append(errSpan(oneLine(c.result)));
    return node;
  }

  const info = parseScreenshot(c.result);
  const parts = [target, info ? info.label : ""].filter(Boolean);
  if (parts.length) {
    const joined = parts.join(" ");
    intent.append(pathSpan(joined, [target, info && info.path].filter(Boolean).join(" ") || joined));
  }
  return node;
}

function actionSummary(op, target, value) {
  if (op === "open") {
    const clean = target ? target.replace(/^https?:\/\//i, "") : "blank tab";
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

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function badge(labelText) {
  const el = document.createElement("span");
  el.className = "t-badge";
  el.textContent = labelText;
  el.title = labelText;
  return el;
}

function pathSpan(textContent, titleText) {
  const el = document.createElement("span");
  el.className = "t-path";
  el.textContent = textContent;
  if (titleText) el.title = titleText;
  return el;
}

function errSpan(textContent) {
  const el = document.createElement("span");
  el.className = "t-err";
  el.textContent = `(${textContent})`;
  return el;
}

function oneLine(said) {
  return String(said || "").replace(/\s+/g, " ").trim();
}

function firstLine(said) {
  return oneLine(String(said || "").split("\n", 1)[0]);
}
