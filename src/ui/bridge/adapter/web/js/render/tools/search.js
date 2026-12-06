// search: the query beside the name, and the numbered title-plus-link hits below it.

import { pre } from "../tools.js";

export const label = () => "Search";

// The query words, for a call whose model wrote no intent.
export function note(c) {
  return String(c.args.query || "");
}

// The provider and hit count beside the card's name.
export function meta(c) {
  const out = [];
  const header = parseHeader(c.result);
  const provider = (header && header.provider) || String(c.args.provider || "").trim();
  if (provider) out.push(provider);
  if (header && header.count) out.push(header.count);
  return out;
}

// The query is already in the head, so omit the redundant request block.
export function head() {
  return null;
}

// Numbered search results: title above, single-line truncated URL below (full URL on hover).
export function tail(c) {
  const raw = c.result.trim();
  if (!raw) return null;

  const parsed = parseResults(c.result);
  if (!parsed.hits.length) return pre(c.result);

  const box = document.createElement("div");
  box.className = "search-list";

  if (parsed.cut) {
    const warn = document.createElement("div");
    warn.className = "search-warn";
    warn.textContent = parsed.cut;
    box.append(warn);
  }

  for (const hit of parsed.hits) {
    box.append(renderHit(hit));
  }
  return box;
}

function renderHit(hit) {
  const item = document.createElement("div");
  item.className = "search-item";

  const num = document.createElement("span");
  num.className = "search-num";
  num.textContent = hit.num;

  const main = document.createElement("div");
  main.className = "search-main";

  const safeHref = isHttpUrl(hit.url) ? hit.url : "";
  const title = document.createElement(safeHref ? "a" : "span");
  title.className = "search-title";
  title.textContent = hit.title;
  if (safeHref) {
    title.href = safeHref;
    title.target = "_blank";
    title.rel = "noopener noreferrer";
  }

  const url = document.createElement("span");
  url.className = "search-url";
  url.textContent = displayUrl(hit.url);
  url.title = hit.url;

  main.append(title, url);
  item.append(num, main);
  return item;
}

function isHttpUrl(url) {
  return /^https?:\/\//i.test(url);
}

function displayUrl(url) {
  return String(url || "").replace(/^https?:\/\//i, "");
}

function parseHeader(text) {
  const first = String(text || "").split("\n", 1)[0].trim();
  if (!first) return null;
  const match = first.match(/^([a-z0-9_-]+):\s*(?:no results|pages?\s+[^,]+,\s*(\d+\s+results?))/i);
  if (!match) return null;
  return {
    provider: match[1],
    count: match[2] || "no results",
  };
}

function parseResults(text) {
  const lines = String(text || "").split("\n");
  const hits = [];
  let cut = "";
  let current = null;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (i === 0 && /^[a-z0-9_-]+:\s*/i.test(line)) continue;

    const trimmed = line.trim();
    if (!trimmed) continue;

    if (!hits.length && trimmed.startsWith("the walk was cut short:")) {
      cut = trimmed;
      continue;
    }

    const hitMatch = line.match(/^(\d+)\.\s+(.+)$/);
    if (hitMatch) {
      current = { num: hitMatch[1], title: hitMatch[2].trim(), url: "" };
      hits.push(current);
      continue;
    }

    if (current && !current.url && /^\s+\S+/.test(line)) {
      current.url = trimmed;
    }
  }

  return { hits: hits.filter((h) => h.url), cut };
}
