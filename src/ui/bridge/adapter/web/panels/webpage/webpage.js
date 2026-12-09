// Webpage drawer: renders the Markdown content a `browser read` call saw.

import { fetchTemplate, clear, ref } from "../../js/core/template.js";
import { give, refresh } from "../../js/components/panels.js";
import { body as renderMarkdown } from "../../js/render/markdown.js";
import { mount as mountFigures } from "../../js/render/figures.js";

const HERE = "/panels/webpage/";

let held = {
  url: "",
  status: "",
  warn: false,
  markdown: "",
};

export function showPage(next) {
  held = {
    url: String(next.url || ""),
    status: String(next.status || ""),
    warn: Boolean(next.warn),
    markdown: String(next.markdown || ""),
  };
  give("webpage");
  refresh("webpage");
}

function fill(root) {
  const urlNode = ref(root, "url");
  const cleanUrl = held.url.trim();
  urlNode.textContent = cleanUrl ? cleanUrl.replace(/^https?:\/\//i, "") : "current tab";
  urlNode.title = cleanUrl;
  if (/^https?:\/\//i.test(cleanUrl)) urlNode.href = cleanUrl;
  else urlNode.removeAttribute("href");

  const stateNode = ref(root, "state");
  if (held.status) {
    stateNode.hidden = false;
    stateNode.textContent = held.status;
    stateNode.dataset.kind = held.warn ? "warn" : "ok";
  } else {
    stateNode.hidden = true;
  }

  const bodyNode = clear(ref(root, "body"));
  if (held.markdown.trim()) {
    bodyNode.innerHTML = renderMarkdown(held.markdown);
    mountFigures(bodyNode);
  } else {
    const empty = document.createElement("div");
    empty.className = "t-empty";
    empty.textContent = "No content captured.";
    bodyNode.append(empty);
  }
}

export function register(registry) {
  registry.register({
    id: "webpage",
    label: "Webpage",
    css: HERE + "webpage.css",
    template: () => fetchTemplate(HERE + "webpage.html"),
    fill,
  });
}
