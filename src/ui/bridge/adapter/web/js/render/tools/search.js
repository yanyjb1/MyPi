// search: the query beside the name, and the numbered hits below it — text rows, or image rows that link the caption to its page and offer the file.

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

// Numbered hits: text rows, or image rows with the caption linked and an open-image button.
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
    box.append(parsed.image ? renderImage(hit) : renderText(hit));
  }
  return box;
}

// A text hit: the title above, the single-line truncated URL below (full URL on hover).
function renderText(hit) {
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

// An image hit: the caption opens its page, then the page address and a button that opens the file itself.
function renderImage(hit) {
  const item = document.createElement("div");
  item.className = "search-item";

  const num = document.createElement("span");
  num.className = "search-num";
  num.textContent = hit.num;

  const main = document.createElement("div");
  main.className = "search-main";

  const page = isHttpUrl(hit.sourceUrl) ? hit.sourceUrl : "";
  const caption = document.createElement(page ? "a" : "span");
  caption.className = "search-title";
  caption.textContent = hit.title;
  if (page) {
    caption.href = page;
    caption.target = "_blank";
    caption.rel = "noopener noreferrer";
  }

  const meta = document.createElement("div");
  meta.className = "search-meta";

  const domain = document.createElement("span");
  domain.className = "search-url";
  domain.textContent = displayUrl(hit.sourceUrl);
  domain.title = hit.sourceUrl;
  meta.append(domain);

  if (isHttpUrl(hit.imageUrl)) {
    const open = document.createElement("a");
    open.className = "img-open";
    open.href = hit.imageUrl;
    open.target = "_blank";
    open.rel = "noopener noreferrer";
    open.textContent = "open image";
    meta.append(open);
  }

  main.append(caption, meta);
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
  const images = first.match(/^(.+?):\s*(?:no images|(\d+)\s+images)\s*$/i);
  if (images) {
    return { provider: images[1].trim(), count: images[2] ? `${images[2]} images` : "no images" };
  }
  const results = first.match(/^(.+?):\s*(?:no results|pages?\s+[^,]+,\s*(\d+\s+results?))/i);
  if (!results) return null;
  return { provider: results[1].trim(), count: results[2] || "no results" };
}

// Both families print a header line, then numbered blocks with indented sub-lines: text carries URL then snippet,
// images carry `image:`/`page:`/`source:`. The presence of any `image:` sub-line marks the whole result as images.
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
      current = { num: hitMatch[1], title: hitMatch[2].trim(), lines: [] };
      hits.push(current);
      continue;
    }

    if (current && /^\s+\S/.test(line)) current.lines.push(trimmed);
  }

  const image = hits.some((h) => h.lines.some((l) => /^image:\s*/i.test(l)));
  for (const hit of hits) {
    if (image) {
      hit.imageUrl = field(hit.lines, "image");
      hit.sourceUrl = field(hit.lines, "page");
    } else {
      hit.url = hit.lines[0] || "";
      hit.snippet = hit.lines[1] || "";
    }
  }

  const usable = hits.filter((h) => (image ? h.imageUrl : h.url));
  return { image, hits: usable, cut };
}

function field(lines, name) {
  const prefix = new RegExp(`^${name}:\\s*`, "i");
  const found = lines.find((l) => prefix.test(l));
  return found ? found.replace(prefix, "") : "";
}
