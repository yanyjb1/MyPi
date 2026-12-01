// The two shapes a tool call takes: one quiet line for the calls whose whole story is one row, and a framed card for
// the rest. Which one a name gets is the same table the terminal front end reads, and only the name and the call's own
// `type` argument decide it.

import { build, text } from "../core/template.js";
import { elapsed, resultText } from "../core/format.js";

// The calls that are always one line, and the ones that are always a card.
const ALWAYS_LINE = new Set(["todo", "read", "cd", "alias", "task"]);
const ALWAYS_CARD = new Set(["shell", "edit", "splice", "write", "grep", "search", "context", "memo"]);

// The four names whose operation decides: a listing stands on one line, and the work itself is framed.
const BY_TYPE = {
  mcp: { line: new Set(["list"]) },
  final: { line: new Set(["submit"]) },
  web: { card: new Set(["eval"]) },
  kairos: { card: new Set(["now", "after", "every", "result"]) },
};

// A tool call's arguments as the page reads them: the object it stands for, or the text it arrived as.
export function parsed(raw) {
  if (!raw) return {};
  if (typeof raw === "object") return raw;
  try {
    return JSON.parse(raw);
  } catch {
    return { raw: String(raw) };
  }
}

// Whether this call is one line or a card.
export function lineForm(name, args) {
  const rules = BY_TYPE[name];
  if (rules) {
    const type = args && typeof args === "object" ? args.type : null;
    if (rules.line) return rules.line.has(type);
    return !rules.card.has(type);
  }
  if (ALWAYS_LINE.has(name)) return true;
  if (ALWAYS_CARD.has(name)) return false;
  // A name this front end has never seen still has to be readable: the framed card says the most.
  return false;
}

// One argument's value as the reader should see it: strings stand as they are, a string that parses as JSON is laid
// out as JSON, and objects and lists are laid out whole rather than as their `String()`.
function shown(value) {
  if (typeof value === "string") {
    const said = value.trim();
    if (said.startsWith("{") || said.startsWith("[")) {
      try {
        return JSON.stringify(JSON.parse(said), null, 2);
      } catch {
        return value;
      }
    }
    return value;
  }
  if (value == null) return String(value);
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}

// The arguments as one flat block: `key: value` per line, a value that is itself many lines continuing under its key.
function listed(args) {
  const pairs = args && typeof args === "object" ? Object.entries(args) : [];
  if (!pairs.length) return "";
  return pairs.map(([k, v]) => k + ": " + shown(v)).join("\n");
}

// One part of a card: its label, and the whole of what it says. The box scrolls inside itself.
function part(label, said, failed) {
  const node = build("tpl-tool-part");
  const head = node.querySelector('[data-ref="label"]');
  head.textContent = failed ? "error" : label;
  node.querySelector('[data-ref="out"]').textContent = said;
  if (failed) node.classList.add("is-error");
  return node;
}

// The one line a folded card shows: the model's own word for the call, or whatever the call is printing right now.
function headline(intent, progress) {
  return intent || progress;
}

// The arguments, whole.
function detail(node, args, result, status) {
  const body = node.querySelector('[data-ref="detail"]');
  const asked = listed(parsed(args));
  if (asked) body.append(part("request", asked, false));
  if (result) body.append(part("result", resultText(result), status === "failed"));
  return body;
}

// The head every shape carries: what the call was, and what it is doing.
function head(node, name, intent, took, progress) {
  text(node, "name", name || "tool");
  text(node, "intent", headline(intent, progress));
  text(node, "took", took ? elapsed(took) : "");
}

// One call as a card: folded until it is clicked, and opened again by a click.
function card(name, args, intent, status, result, took, progress) {
  const node = build("tpl-tool");
  node.dataset.state = status || "running";
  head(node, name, intent, took, progress);
  text(node, "state", status === "running" ? "running" : status === "failed" ? "err" : "ok");
  detail(node, args, result, status);
  return node;
}

// One call as a line: no frame, nothing to unfold, and the same four facts.
function line(name, intent, status, took, progress) {
  const node = build("tpl-tool-line");
  node.dataset.state = status || "running";
  head(node, name, intent, took, progress);
  return node;
}

// The shape this call takes.
export function view(name, args, intent, status, result, took, progress) {
  return lineForm(name, parsed(args))
    ? line(name, intent, status, took, progress)
    : card(name, args, intent, status, result, took, progress);
}

// The head alone, brought up to date on a call that is still running: arguments arrive by the thousand, and laying
// the whole card again for each of them is a page's work each time.
export function restate(node, name, intent, status, took, progress) {
  node.dataset.state = status || "running";
  head(node, name, intent, took, progress);
  text(node, "state", status === "running" ? "running" : status === "failed" ? "err" : "ok");
}
