// Approval card mounted above the composer: scrollable syntax-highlighted command preview,
// symmetric allow/deny actions, optional deny reason input, and safe numeric/letter shortcuts.

import { decideAudit } from "../../core/api.js";
import { announce, state } from "../../core/store.js";
import { at } from "../../core/template.js";
import { block } from "../../render/highlight.js";
import { plain } from "../../render/spans.js";
import { value as sayValue } from "./say.js";

const GUARD_MS = 150;

let renderedId = null;
let renderedCount = 0;
let shownAt = 0;
let reasonInput = null;
let bound = false;

function current() {
  const held = state.session;
  if (!held || !Array.isArray(held.audits) || !held.audits.length) return null;
  return { held, ask: held.audits[0], count: held.audits.length };
}

function isDeny(decision) {
  return decision === "deny" || decision === "deny_session" || decision === "deny_project";
}

function submitDecision(decision) {
  const info = current();
  if (!info) return;
  const { held, ask } = info;
  const hasPattern = ask.patterns.length > 0;
  if (!hasPattern && decision !== "allow" && decision !== "deny") return;
  const reason = isDeny(decision) && reasonInput ? reasonInput.value.trim() : "";
  if (reasonInput) reasonInput.value = "";
  held.audits = held.audits.filter((item) => item.id !== ask.id);
  announce("audit");
  decideAudit(held.id, ask.id, decision, reason || undefined);
}

function actionPairs(hasPattern) {
  const pairs = [
    [
      { decision: "allow", label: "allow this time", keys: "y/1", cls: "allow" },
      { decision: "deny", label: "deny this time", keys: "n/4/esc", cls: "deny" },
    ],
  ];
  if (hasPattern) {
    pairs.push(
      [
        { decision: "allow_session", label: "allow this session", keys: "s/2", cls: "allow" },
        { decision: "deny_session", label: "deny this session", keys: "d/5", cls: "deny" },
      ],
      [
        { decision: "allow_project", label: "allow in project", keys: "Y/3", cls: "allow" },
        { decision: "deny_project", label: "deny in project", keys: "N/6", cls: "deny" },
      ],
    );
  }
  return pairs;
}

function makeButton(spec) {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = `btn audit-btn ${spec.cls}`;
  btn.dataset.decision = spec.decision;

  const text = document.createElement("span");
  text.textContent = spec.label;
  btn.appendChild(text);

  const hint = document.createElement("kbd");
  hint.className = "audit-kbd";
  hint.textContent = spec.keys;
  btn.appendChild(hint);

  btn.addEventListener("click", () => submitDecision(spec.decision));
  return btn;
}

export function draw() {
  const box = at("audit");
  if (!box) return;
  const info = current();
  if (!info) {
    if (renderedId !== null) {
      renderedId = null;
      renderedCount = 0;
      reasonInput = null;
      box.replaceChildren();
    }
    box.hidden = true;
    return;
  }

  const { ask, count } = info;
  box.hidden = false;

  if (renderedId === ask.id && renderedCount === count) return;
  if (renderedId === ask.id && renderedCount !== count) {
    renderedCount = count;
    const tag = box.querySelector("[data-ref='count']");
    if (tag) {
      tag.textContent = count > 1 ? `[1/${count}]` : "";
      tag.hidden = count <= 1;
    }
    return;
  }

  renderedId = ask.id;
  renderedCount = count;
  shownAt = performance.now();

  const head = document.createElement("div");
  head.className = "audit-head";

  const title = document.createElement("span");
  title.className = "audit-title";
  title.textContent = ask.reasons ? `${ask.tool} · ${ask.reasons}` : ask.tool;
  head.appendChild(title);

  const badge = document.createElement("span");
  badge.className = "audit-count";
  badge.dataset.ref = "count";
  badge.textContent = count > 1 ? `[1/${count}]` : "";
  badge.hidden = count <= 1;
  head.appendChild(badge);

  const cmdWrap = document.createElement("div");
  cmdWrap.className = "audit-cmd-wrap";
  const pre = document.createElement("pre");
  pre.className = "audit-cmd";
  const code = document.createElement("code");
  code.textContent = ask.detail;
  pre.appendChild(code);
  cmdWrap.appendChild(pre);

  const frag = document.createDocumentFragment();
  frag.append(head, cmdWrap);

  if (ask.patterns.length > 0) {
    const pat = document.createElement("div");
    pat.className = "audit-pattern";
    pat.textContent = `pattern: ${ask.patterns.join(", ")}`;
    frag.appendChild(pat);
  }

  const grid = document.createElement("div");
  grid.className = "audit-actions";
  for (const [left, right] of actionPairs(ask.patterns.length > 0)) {
    grid.append(makeButton(left), makeButton(right));
  }
  frag.appendChild(grid);

  const reasonRow = document.createElement("div");
  reasonRow.className = "audit-reason-row";
  const input = document.createElement("input");
  input.type = "text";
  input.className = "audit-reason";
  input.placeholder = "optional deny reason…";
  input.spellcheck = false;
  input.autocomplete = "off";
  input.setAttribute("aria-label", "deny reason");
  reasonRow.appendChild(input);
  frag.appendChild(reasonRow);

  reasonInput = input;
  box.replaceChildren(frag);

  const table = plain(ask.spans);
  if (table.size) block(code, table, 1);
}

function decisionForKey(event, hasPattern, allowLetters) {
  switch (event.key) {
    case "1":
      return "allow";
    case "2":
      return hasPattern ? "allow_session" : null;
    case "3":
      return hasPattern ? "allow_project" : null;
    case "4":
    case "Escape":
      return "deny";
    case "5":
      return hasPattern ? "deny_session" : null;
    case "6":
      return hasPattern ? "deny_project" : null;
    default:
      break;
  }
  if (!allowLetters) return null;
  switch (event.key) {
    case "y":
      return "allow";
    case "s":
    case "S":
      return hasPattern ? "allow_session" : null;
    case "Y":
      return hasPattern ? "allow_project" : null;
    case "n":
      return "deny";
    case "d":
    case "D":
      return hasPattern ? "deny_session" : null;
    case "N":
      return hasPattern ? "deny_project" : null;
    default:
      return null;
  }
}

function onKeyDown(event) {
  const info = current();
  if (!info) return;
  if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
  if (document.querySelector("dialog[open]")) return;
  const menu = at("complete-menu");
  if (menu && !menu.hidden) return;
  if (performance.now() - shownAt < GUARD_MS) return;

  const target = event.target;
  if (reasonInput && target === reasonInput) {
    if (event.key === "Enter") {
      event.preventDefault();
      submitDecision("deny");
    } else if (event.key === "Escape") {
      event.preventDefault();
      if (reasonInput.value) reasonInput.value = "";
      else submitDecision("deny");
    }
    return;
  }

  const say = at("say");
  const inSay = Boolean(say && (target === say || say.contains(target)));
  let allowLetters = true;
  if (inSay) {
    if (sayValue(say).trim().length > 0) return;
    allowLetters = false;
  } else if (
    target instanceof HTMLElement &&
    (target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.tagName === "SELECT" ||
      target.isContentEditable)
  ) {
    return;
  }

  const decision = decisionForKey(event, info.ask.patterns.length > 0, allowLetters);
  if (!decision) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  submitDecision(decision);
}

export function wire() {
  if (bound) return;
  bound = true;
  // Capture phase lets Escape resolve an active approval before closing the side drawer.
  window.addEventListener("keydown", onKeyDown, true);
}
