// The figures view: a fenced `figures` block's pictures and prose laid as a flat-cornered editorial card, with per-image copy and zoom and a whole-card PNG export.

import { esc, inline as mdInline } from "./markdown.js";

const IMG = /^!\[([^\]]*)\]\(([^)\s]+)\)\s*$/;
const clamp = (n, min, max) => Math.max(min, Math.min(max, n));

const inline = (text) => mdInline(text).replace(/\n/g, "<br>");

// The block cut into tokens in source order: an image line stands alone, the lines between images gather into a heading, a callout, a list, or a paragraph.
function tokenize(raw) {
  const list = [];
  let buf = [];
  const flush = () => {
    if (!buf.length) return;
    const text = buf.join("\n").trim();
    buf = [];
    if (!text) return;
    for (const block of text.split(/\n{2,}/)) {
      const said = block.trim();
      if (!said) continue;
      const rows = said.split("\n");
      if (rows.length === 1 && /^#{1,4}\s+/.test(rows[0])) {
        list.push({ type: "heading", text: rows[0].replace(/^#{1,4}\s+/, "") });
      } else if (rows.every((line) => /^>\s?/.test(line.trim()))) {
        list.push({ type: "callout", text: rows.map((line) => line.trim().replace(/^>\s?/, "")).join("\n") });
      } else if (rows.every((line) => /^[-*]\s+/.test(line.trim()))) {
        list.push({ type: "list", items: rows.map((line) => line.trim().replace(/^[-*]\s+/, "")) });
      } else {
        list.push({ type: "text", text: said });
      }
    }
  };
  for (const line of String(raw ?? "").split(/\r?\n/)) {
    const found = line.trim().match(IMG);
    if (found) {
      flush();
      list.push({ type: "image", caption: found[1].trim(), url: found[2].trim() });
    } else {
      buf.push(line);
    }
  }
  flush();
  return list;
}

// The tokens gathered into the layouts: one picture pairs with the text beside it, two compare, three bend into a collage, four or more flow, and a lone picture that no text follows stands wide.
function group(tokens) {
  const groups = [];
  let i = 0;
  let pairs = 0;
  let seq = 1;
  const pairable = (token) => token && (token.type === "text" || token.type === "list");
  while (i < tokens.length) {
    const cur = tokens[i];
    if (cur.type !== "image") {
      groups.push({ kind: cur.type, token: cur });
      i += 1;
      continue;
    }
    let j = i + 1;
    while (j < tokens.length && tokens[j].type === "image") j += 1;
    const images = tokens.slice(i, j).map((img) => ({ ...img, num: seq++ }));
    const next = tokens[j];
    if (images.length === 1 && pairable(next)) {
      const body = [];
      let k = j;
      while (k < tokens.length && pairable(tokens[k]) && body.length < 2) {
        body.push(tokens[k]);
        k += 1;
      }
      groups.push({ kind: "pair", reverse: pairs % 2 === 1, image: images[0], body });
      pairs += 1;
      i = k;
      continue;
    }
    if (images.length === 2 && pairable(next)) {
      groups.push({ kind: "compare", images, text: next });
      i = j + 1;
      continue;
    }
    if (images.length === 3) {
      groups.push({ kind: "bento", images });
    } else if (images.length >= 2) {
      groups.push({ kind: "gallery", images });
    } else {
      groups.push({ kind: "wide", image: images[0] });
    }
    i = j;
  }
  return groups;
}

// The empty slot a picture is laid into: its address, its caption, and the number the hover badge shows.
function slot(image) {
  return (
    '<span class="fig-host" data-fig-host data-src="' +
    esc(image.url) +
    '" data-cap="' +
    esc(image.caption) +
    '" data-num="' +
    image.num +
    '"></span>'
  );
}

function textOf(token) {
  switch (token.type) {
    case "heading":
      return '<h3 class="fig-heading">' + inline(token.text) + "</h3>";
    case "callout":
      return '<blockquote class="fig-callout">' + inline(token.text) + "</blockquote>";
    case "list":
      return '<ul class="fig-list">' + token.items.map((item) => "<li>" + inline(item) + "</li>").join("") + "</ul>";
    default:
      return '<p class="fig-prose">' + inline(token.text) + "</p>";
  }
}

function draw(g) {
  if (g.token) return textOf(g.token);
  switch (g.kind) {
    case "wide":
      return '<div class="fig-wide">' + slot(g.image) + "</div>";
    case "pair": {
      const chars = g.body.reduce((n, t) => n + (t.text || (t.items || []).join("")).length, 0);
      const inner = g.body.map(textOf).join("");
      return (
        '<div class="fig-pair' +
        (g.reverse ? " reverse" : "") +
        '" data-fig-pair data-chars="' +
        chars +
        '">' +
        slot(g.image) +
        '<div class="fig-pair-text">' +
        inner +
        "</div></div>"
      );
    }
    case "compare":
      return (
        '<div class="fig-compare"><div class="fig-compare-grid">' +
        g.images.map(slot).join("") +
        "</div>" +
        textOf(g.text) +
        "</div>"
      );
    case "bento":
      return '<div class="fig-bento">' + g.images.map(slot).join("") + "</div>";
    case "gallery":
      return '<div class="fig-gallery" data-fig-gallery>' + g.images.map(slot).join("") + "</div>";
    default:
      return "";
  }
}

// The block arrives with its own fence lines; the body is what lies between them.
function unfence(raw) {
  const rows = String(raw ?? "").split(/\r?\n/);
  if (rows.length && /^\s*(```|~~~)/.test(rows[0])) rows.shift();
  for (let i = rows.length - 1; i >= 0; i -= 1) {
    if (!rows[i].trim()) continue;
    if (/^\s*(```|~~~)/.test(rows[i])) rows.splice(i, 1);
    break;
  }
  return rows.join("\n");
}

// The whole block as one card: its head with the export actions, and its body of laid groups.
export function renderFigures(source) {
  const body = group(tokenize(unfence(source)))
    .map(draw)
    .join("");
  return (
    '<div class="fig-card" data-fig-card>' +
    '<div class="fig-head"><span class="fig-badge">FIGURES</span>' +
    '<div class="fig-actions">' +
    '<button type="button" class="fig-btn" data-fig-act="copy-card">Copy Card</button>' +
    '<button type="button" class="fig-btn" data-fig-act="export">Export PNG</button>' +
    "</div></div>" +
    '<div class="fig-body">' +
    body +
    "</div></div>"
  );
}

// A picture's slot turned real: the frame, the hover number and buttons, the caption, and the load that decides how wide the column may be.
function buildFigure(host) {
  const url = host.dataset.src || "";
  const cap = host.dataset.cap || "";
  const num = Number(host.dataset.num) || 1;

  const figure = document.createElement("figure");
  figure.className = "fig-item";
  if (cap) figure.dataset.cap = cap;

  const media = document.createElement("div");
  media.className = "fig-media";

  const img = document.createElement("img");
  img.alt = cap || "figure";
  img.loading = "lazy";

  const badge = document.createElement("span");
  badge.className = "fig-num";
  badge.textContent = "FIG." + String(num).padStart(2, "0");

  const tools = document.createElement("div");
  tools.className = "fig-item-tools";
  tools.append(miniBtn("copy-image", "Copy Image"), miniBtn("zoom", "Zoom"));

  media.append(img, badge, tools);
  figure.append(media);
  if (cap) {
    const caption = document.createElement("figcaption");
    caption.className = "fig-caption";
    caption.textContent = cap;
    figure.append(caption);
  }

  let settled = false;
  const onLoad = () => {
    if (settled) return;
    settled = true;
    const ratio = img.naturalWidth / Math.max(1, img.naturalHeight);
    figure.dataset.ratio = String(ratio);
    const gallery = figure.closest("[data-fig-gallery]");
    if (gallery) {
      layoutGallery(gallery);
      return;
    }
    const pair = figure.closest("[data-fig-pair]");
    if (pair) {
      media.style.maxWidth = Math.max(220, Math.round(ratio * 420)) + "px";
      tunePair(pair, ratio);
      return;
    }
    const compare = figure.closest(".fig-compare");
    if (compare) {
      media.style.setProperty("--fig-ratio", String(ratio));
      tuneCompare(compare);
      return;
    }
    const bento = figure.closest(".fig-bento");
    if (bento) {
      media.style.setProperty("--fig-ratio", String(ratio));
      tuneBento(bento);
      return;
    }
    // Standalone wide figure: scale up small images and cap height via max-width so the frame hugs the image tightly.
    media.style.maxWidth = Math.max(240, Math.round(ratio * 480)) + "px";
  };
  img.addEventListener("load", onLoad);
  img.addEventListener("error", () => {
    settled = true;
    media.textContent = "";
    const failed = document.createElement("div");
    failed.className = "fig-fallback";
    const said = document.createElement("span");
    said.textContent = cap || "image unavailable";
    failed.append(said);
    if (url) {
      const link = document.createElement("a");
      link.href = url;
      link.target = "_blank";
      link.rel = "noreferrer";
      link.textContent = "open";
      failed.append(link);
    }
    media.append(failed);
    const gallery = figure.closest("[data-fig-gallery]");
    if (gallery) layoutGallery(gallery);
  });
  img.src = url;
  if (img.complete && img.naturalWidth > 0) onLoad();
  return figure;
}

function miniBtn(act, label) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "fig-mini-btn";
  button.dataset.figAct = act;
  button.textContent = label;
  return button;
}

// A wide picture beside text drops the two-column split; a tall picture with a long text narrows its column, a short text lets a square or landscape one widen.
function tunePair(pair, ratio) {
  const chars = Number(pair.dataset.chars) || 0;
  if (ratio >= 2) pair.classList.add("is-wide");
  else if (ratio < 0.88 && chars > 55) {
    pair.style.setProperty("--fig-col-a", "0.72fr");
    pair.style.setProperty("--fig-col-b", "1.35fr");
  } else if (ratio >= 1.15 && chars < 65) {
    pair.style.setProperty("--fig-col-a", "1.25fr");
    pair.style.setProperty("--fig-col-b", "0.95fr");
  }
}

// Two compared pictures share row space by clamped true ratios without cropping; extreme mismatches stack cleanly.
function tuneCompare(compare) {
  const items = [...compare.querySelectorAll(".fig-compare-grid > .fig-item")];
  if (!items.length) return;
  const loaded = items.map((item) => Number(item.dataset.ratio)).filter((r) => r > 0);
  const stack = loaded.length === 2 && Math.max(...loaded) / Math.min(...loaded) >= 2.6;
  compare.classList.toggle("is-stack", stack);
  for (const item of items) {
    const ratio = Number(item.dataset.ratio) || 1.33;
    item.style.setProperty("--fig-flex", stack ? "1" : String(clamp(ratio, 0.55, 2.6)));
  }
}

// Three pictures pick a lead-left or lead-top bento and compute column shares from their true ratios so nothing crops.
function tuneBento(bento) {
  const items = [...bento.querySelectorAll(":scope > .fig-item")];
  if (items.length !== 3) return;
  const r0 = Number(items[0].dataset.ratio);
  const r1 = Number(items[1].dataset.ratio) || 1.33;
  const r2 = Number(items[2].dataset.ratio) || 1.33;
  if (!r0) return;
  const isTop = r0 >= 1.45;
  bento.classList.toggle("is-top", isTop);
  if (isTop) {
    bento.style.setProperty("--fig-bento-b1", String(clamp(r1, 0.55, 2.6)));
    bento.style.setProperty("--fig-bento-b2", String(clamp(r2, 0.55, 2.6)));
  } else {
    // Side stack matches the lead height when right-col width ratio equals 1 / (1/r1 + 1/r2).
    const rightShare = 1 / (1 / clamp(r1, 0.5, 3) + 1 / clamp(r2, 0.5, 3));
    const total = r0 + rightShare;
    const leftPct = clamp(r0 / total, 0.3, 0.72);
    bento.style.setProperty("--fig-bento-a", leftPct.toFixed(3) + "fr");
    bento.style.setProperty("--fig-bento-b", (1 - leftPct).toFixed(3) + "fr");
  }
}

// The gallery's pictures share a row height that follows their clamped true ratios without cropping.
function layoutGallery(gallery) {
  const items = [...gallery.querySelectorAll(".fig-item")];
  if (!items.length) return;
  const width = gallery.clientWidth || 680;
  const narrow = width < 520;
  gallery.dataset.layoutBucket = narrow ? "narrow" : "wide";
  const maxCols = narrow ? 2 : 3;
  const maxSum = narrow ? 2.2 : 4.2;
  const ratios = items.map((item) => Number(item.dataset.ratio) || 1.33);
  const effRatios = ratios.map((r) => clamp(r, 0.55, 2.8));
  let row = [];
  let sum = 0;
  const flush = () => {
    if (!row.length) return;
    const line = document.createElement("div");
    line.className = "fig-gallery-row";
    const single = row.length === 1;
    if (single) line.classList.add("is-single");
    for (const item of row) {
      const idx = items.indexOf(item);
      const ratio = ratios[idx];
      const eff = effRatios[idx];
      const media = item.querySelector(".fig-media");
      if (single) {
        item.style.flex = "0 1 auto";
        item.style.width = "100%";
        if (media) {
          media.style.height = "";
          media.style.removeProperty("--fig-ratio");
          media.style.maxWidth = Math.max(240, Math.round(ratio * 440)) + "px";
        }
      } else {
        item.style.flex = eff + " 1 0%";
        item.style.width = "";
        if (media) {
          media.style.height = "";
          media.style.maxWidth = "";
          if (item.dataset.ratio) media.style.setProperty("--fig-ratio", String(ratio));
        }
      }
      line.append(item);
    }
    gallery.append(line);
    row = [];
    sum = 0;
  };
  gallery.textContent = "";
  items.forEach((item, idx) => {
    const eff = effRatios[idx];
    if (row.length >= maxCols || (row.length > 0 && sum + eff > maxSum)) flush();
    row.push(item);
    sum += eff;
  });
  flush();
}

const galleryObserver =
  typeof ResizeObserver !== "undefined"
    ? new ResizeObserver((entries) => {
        for (const entry of entries) {
          const gallery = entry.target;
          const bucket = entry.contentRect.width < 520 ? "narrow" : "wide";
          if (gallery.dataset.layoutBucket && gallery.dataset.layoutBucket !== bucket) {
            layoutGallery(gallery);
          }
        }
      })
    : null;

// One listener for the whole page: the hover buttons, the card actions, and the click on a picture that opens the lightbox.
function wire() {
  document.addEventListener("click", (event) => {
    const mini = event.target.closest(".fig-mini-btn");
    if (mini) {
      event.stopPropagation();
      const figure = mini.closest(".fig-item");
      const img = figure && figure.querySelector("img");
      if (mini.dataset.figAct === "copy-image") copyImage(img);
      else openLightbox(figure);
      return;
    }
    const action = event.target.closest(".fig-btn");
    if (action) {
      const card = action.closest("[data-fig-card]");
      if (!card) return;
      if (action.dataset.figAct === "copy-card") copyCard(card);
      else if (action.dataset.figAct === "export") exportCard(card);
      return;
    }
    const media = event.target.closest(".fig-media");
    if (media) {
      const figure = media.closest(".fig-item");
      const img = media.querySelector("img");
      if (img && img.naturalWidth) openLightbox(figure);
    }
  });
  const box = document.getElementById("fig-lightbox");
  if (box)
    box.addEventListener("click", (event) => {
      if (event.target === box) closeLightbox();
    });
  const prev = document.getElementById("fig-lightbox-prev");
  if (prev)
    prev.addEventListener("click", (event) => {
      event.stopPropagation();
      stepLightbox(-1);
    });
  const next = document.getElementById("fig-lightbox-next");
  if (next)
    next.addEventListener("click", (event) => {
      event.stopPropagation();
      stepLightbox(1);
    });
  document.addEventListener("keydown", (event) => {
    const lb = document.getElementById("fig-lightbox");
    if (!lb || !lb.classList.contains("open")) return;
    if (event.key === "Escape") {
      closeLightbox();
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      stepLightbox(-1);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      stepLightbox(1);
    }
  });
}

// Bound once as the module loads: these page-wide listeners belong to the page, not to each render that draws a figure.
wire();

// Turn every empty slot under a root into a real figure, then settle each gallery whose pictures are now in place. Safe to call again: a slot binds once.
export function mount(root) {
  if (!root) return;
  // A stream frame re-mounts every frame it grows; an ordinary body carries no host and no gallery, so it stops here before any scan.
  if (!root.querySelector("[data-fig-host],[data-fig-gallery]")) return;
  for (const host of root.querySelectorAll("[data-fig-host]:not([data-fig-bound])")) {
    host.dataset.figBound = "1";
    host.replaceWith(buildFigure(host));
  }
  for (const gallery of root.querySelectorAll("[data-fig-gallery]")) {
    if (!gallery.querySelector(".fig-gallery-row")) layoutGallery(gallery);
    if (galleryObserver && !gallery.dataset.figObserved) {
      gallery.dataset.figObserved = "1";
      galleryObserver.observe(gallery);
    }
  }
}

function copyImage(img) {
  if (!img || !img.naturalWidth) {
    toast("Image not ready yet");
    return;
  }
  const canvas = document.createElement("canvas");
  canvas.width = img.naturalWidth;
  canvas.height = img.naturalHeight;
  canvas.getContext("2d").drawImage(img, 0, 0);
  try {
    canvas.toBlob((blob) => writeBlob(blob, "Original image copied to clipboard"), "image/png");
  } catch {
    toast("This image cannot be copied (cross-origin)");
  }
}

async function copyCard(card) {
  let blob;
  try {
    blob = await renderCard(card);
  } catch {
    toast("This card cannot be copied (cross-origin image)");
    return;
  }
  writeBlob(blob, "Card copied to clipboard");
}

async function exportCard(card) {
  let blob;
  try {
    blob = await renderCard(card);
  } catch {
    toast("This card cannot be exported (cross-origin image)");
    return;
  }
  if (!blob) {
    toast("Export failed");
    return;
  }
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  link.download = "mypi-figure-" + Date.now() + ".png";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  toast("High-resolution PNG exported");
}

async function writeBlob(blob, ok) {
  if (!blob) {
    toast("This image cannot be copied (cross-origin)");
    return;
  }
  try {
    if (!navigator.clipboard || !window.ClipboardItem) {
      toast("Clipboard image write is not supported here");
      return;
    }
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
    toast(ok);
  } catch {
    toast("Copy failed, check clipboard permission");
  }
}

// The card drawn onto a canvas at twice its size, its live layout coordinates replayed one block at a time so the PNG matches what stands.
function renderCard(card) {
  return new Promise((resolve, reject) => {
    const body = card.querySelector(".fig-body");
    if (!body) {
      resolve(null);
      return;
    }
    const box = body.getBoundingClientRect();
    const pad = 20;
    const scale = 2;
    const cs = getComputedStyle(document.documentElement);
    const color = (name) => "rgb(" + cs.getPropertyValue(name).trim() + ")";
    const bg = color("--layer-1");
    const cardBg = color("--base");
    const border = color("--line");
    const border2 = color("--line-2");
    const accent = color("--accent");
    const ink = color("--ink");
    const ink2 = color("--ink-2");
    const ink3 = color("--ink-3");

    const canvas = document.createElement("canvas");
    canvas.width = Math.round((box.width + pad * 2) * scale);
    canvas.height = Math.round((box.height + pad * 2 + 26) * scale);
    const ctx = canvas.getContext("2d");
    ctx.scale(scale, scale);
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, box.width + pad * 2, box.height + pad * 2 + 26);

    const ox = (el) => el.getBoundingClientRect().left - box.left + pad;
    const oy = (el) => el.getBoundingClientRect().top - box.top + pad;

    try {
      for (const blk of body.querySelectorAll(".fig-pair, .fig-compare")) {
        const r = blk.getBoundingClientRect();
        ctx.fillStyle = cardBg;
        ctx.fillRect(ox(blk), oy(blk), r.width, r.height);
        ctx.strokeStyle = border;
        ctx.strokeRect(ox(blk), oy(blk), r.width, r.height);
      }

      for (const quote of body.querySelectorAll(".fig-callout")) {
        const r = quote.getBoundingClientRect();
        ctx.fillStyle = cardBg;
        ctx.fillRect(ox(quote), oy(quote), r.width, r.height);
        ctx.fillStyle = accent;
        ctx.fillRect(ox(quote), oy(quote), 3, r.height);
        ctx.fillStyle = ink2;
        ctx.textBaseline = "top";
        ctx.font = "13.5px sans-serif";
        drawText(ctx, quote.textContent, ox(quote) + 14, oy(quote) + 10, r.width - 28, 22);
      }

      for (const media of body.querySelectorAll(".fig-media")) {
        const img = media.querySelector("img");
        const r = media.getBoundingClientRect();
        const x = ox(media);
        const y = oy(media);
        ctx.save();
        ctx.beginPath();
        ctx.rect(x, y, r.width, r.height);
        ctx.clip();
        if (img && img.complete && img.naturalWidth > 0) {
          const ir = img.naturalWidth / img.naturalHeight;
          const br = r.width / r.height;
          let dw = r.width;
          let dh = r.height;
          let dx = x;
          let dy = y;
          if (getComputedStyle(img).objectFit === "cover") {
            if (ir > br) {
              dw = r.height * ir;
              dx = x - (dw - r.width) / 2;
            } else {
              dh = r.width / ir;
              dy = y - (dh - r.height) / 2;
            }
          } else if (ir > br) {
            dh = r.width / ir;
            dy = y + (r.height - dh) / 2;
          } else {
            dw = r.height * ir;
            dx = x + (r.width - dw) / 2;
          }
          ctx.drawImage(img, dx, dy, dw, dh);
        }
        ctx.restore();
        ctx.strokeStyle = border;
        ctx.strokeRect(x, y, r.width, r.height);
      }

      ctx.textBaseline = "top";
      for (const heading of body.querySelectorAll(".fig-heading")) {
        const r = heading.getBoundingClientRect();
        ctx.fillStyle = ink;
        ctx.font = "600 16px sans-serif";
        ctx.fillText(heading.textContent, ox(heading), oy(heading));
        ctx.fillStyle = border;
        ctx.fillRect(ox(heading), oy(heading) + r.height - 1, r.width, 1);
      }

      for (const para of body.querySelectorAll(".fig-prose")) {
        const r = para.getBoundingClientRect();
        ctx.fillStyle = ink2;
        ctx.font = "14px sans-serif";
        drawText(ctx, para.textContent, ox(para), oy(para) + 2, r.width, 23);
      }

      for (const item of body.querySelectorAll(".fig-list li")) {
        const r = item.getBoundingClientRect();
        ctx.fillStyle = ink2;
        ctx.font = "14px sans-serif";
        ctx.fillText("•", ox(item) - 12, oy(item) + 2);
        drawText(ctx, item.textContent, ox(item), oy(item) + 2, r.width, 23);
      }

      for (const caption of body.querySelectorAll(".fig-caption")) {
        const r = caption.getBoundingClientRect();
        ctx.fillStyle = border2;
        ctx.fillRect(ox(caption), oy(caption) + 1, 2, r.height - 2);
        ctx.fillStyle = ink3;
        ctx.font = "12px sans-serif";
        drawText(ctx, caption.textContent, ox(caption) + 8, oy(caption) + 1, r.width - 8, 17);
      }

      ctx.fillStyle = ink3;
      ctx.font = "11px monospace";
      ctx.fillText("MYPI // FIGURES", pad, box.height + pad + 8);
      canvas.toBlob((blob) => resolve(blob), "image/png");
    } catch (error) {
      reject(error);
    }
  });
}

function drawText(ctx, text, x, y, width, lineHeight) {
  let cursor = y;
  for (const para of String(text ?? "").split("\n")) {
    let line = "";
    for (const ch of para) {
      const test = line + ch;
      if (ctx.measureText(test).width > width && line) {
        ctx.fillText(line, x, cursor);
        line = ch;
        cursor += lineHeight;
      } else {
        line = test;
      }
    }
    if (line) {
      ctx.fillText(line, x, cursor);
      cursor += lineHeight;
    }
  }
}

let lbItems = [];
let lbIndex = -1;
let lbOpener = null;

function showLightboxItem(index) {
  if (!lbItems.length) return;
  lbIndex = ((index % lbItems.length) + lbItems.length) % lbItems.length;
  const item = lbItems[lbIndex];
  const img = document.getElementById("fig-lightbox-img");
  if (img) {
    img.src = item.src;
    img.alt = item.cap || "figure";
  }
  const label = document.getElementById("fig-lightbox-cap");
  if (label) label.textContent = item.cap || "";
  const multi = lbItems.length > 1;
  const count = document.getElementById("fig-lightbox-count");
  if (count) {
    count.hidden = !multi;
    count.textContent = multi
      ? String(lbIndex + 1).padStart(2, "0") + " / " + String(lbItems.length).padStart(2, "0")
      : "";
  }
  const prev = document.getElementById("fig-lightbox-prev");
  const next = document.getElementById("fig-lightbox-next");
  if (prev) prev.hidden = !multi;
  if (next) next.hidden = !multi;
}

function stepLightbox(delta) {
  if (lbItems.length <= 1) return;
  showLightboxItem(lbIndex + delta);
}

function openLightbox(figure) {
  const box = document.getElementById("fig-lightbox");
  if (!box || !figure) return;
  const img = figure.querySelector("img");
  if (!img || !img.src) return;
  const card = figure.closest("[data-fig-card]");
  const figures = card ? [...card.querySelectorAll(".fig-item")] : [figure];
  lbItems = [];
  let start = 0;
  for (const el of figures) {
    const pic = el.querySelector("img");
    if (!pic || !pic.src || !pic.naturalWidth) continue;
    if (el === figure) start = lbItems.length;
    lbItems.push({ src: pic.src, cap: el.dataset.cap || "" });
  }
  if (!lbItems.length) lbItems.push({ src: img.src, cap: figure.dataset.cap || "" });
  lbOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  showLightboxItem(start);
  box.classList.add("open");
  const next = document.getElementById("fig-lightbox-next");
  if (lbItems.length > 1 && next) next.focus();
  else box.focus();
}

function closeLightbox() {
  const box = document.getElementById("fig-lightbox");
  if (box) box.classList.remove("open");
  lbItems = [];
  lbIndex = -1;
  if (lbOpener && lbOpener.isConnected) lbOpener.focus();
  lbOpener = null;
}

let toastTimer = 0;

function toast(message) {
  const el = document.getElementById("fig-toast");
  if (!el) return;
  el.textContent = message;
  el.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove("show"), 2400);
}
