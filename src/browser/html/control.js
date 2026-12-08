(SCOPE, FILTER) => {
  const body = document.body;
  if (!body) return JSON.stringify({ text: 0, html: "", items: [] });
  const GLOBAL = FILTER.tags.concat(FILTER.classes.map((token) => "." + CSS.escape(token))).join(", ");
  const MARK = "data-mypi-at";
  const IGNORE = "data-mypi-ignore";
  const BREAKS = [
    "p",
    "div",
    "li",
    "tr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "section",
    "table",
    "dd",
    "dt",
    "td",
    "th",
    "blockquote",
    "pre",
  ];
  // Attributes a page hangs its own interaction on, whatever the element is.
  const HANDLERS = ["onclick", "onmousedown", "onmouseup", "onpointerdown", "onkeydown", "onchange"];
  // The interactive elements a plain pointer style must never carve out of: their words are their parent's.
  const NATIVE = "a[href],button,select,textarea,summary,input";
  const clean = (s) => (s || "").replace(/\s+/g, " ").trim();
  const clip = (s) => (s.length > 60 ? s.slice(0, 60) + "…" : s);

  // The interaction roles a page hangs its behaviour on; an element wearing one is a control whatever its tag.
  const ROLES = [
    "button",
    "link",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "tab",
    "checkbox",
    "radio",
    "switch",
    "option",
    "combobox",
    "slider",
    "searchbox",
    "textbox",
  ];
  // The roles whose whole point is text a person types, so a widget wearing one reads as a field rather than a button.
  const EDITABLE = ["textbox", "searchbox", "combobox", "slider"];
  const role = (el) => (el.getAttribute("role") || "").trim().toLowerCase();
  // Whether a person can type into the element, whichever semantic carries it: a native field, a contenteditable host, or a widget role.
  const is_field = (el) => {
    const tag = el.tagName.toLowerCase();
    if (tag === "textarea" || tag === "select") return true;
    if (tag === "input")
      return !["button", "submit", "reset", "image", "checkbox", "radio", "range", "file", "color"].includes(
        (el.getAttribute("type") || "text").toLowerCase(),
      );
    return el.isContentEditable || EDITABLE.includes(role(el));
  };
  // A field's own label: the one a page ties to it by id, or the label it sits inside; many forms name a bare field only this way.
  const label_of = (el) => {
    const tag = el.tagName.toLowerCase();
    if (tag !== "input" && tag !== "textarea" && tag !== "select") return "";
    const tied = el.id && document.querySelector('label[for="' + CSS.escape(el.id) + '"]');
    const wrap = tied || el.closest("label");
    return wrap ? clip(clean(wrap.innerText || wrap.textContent)) : "";
  };

  // A name a page hangs on one element and nowhere else: the first stable attribute whose value finds this one element alone, so the address survives a page that reranks its siblings.
  const anchor = (el) => {
    for (const key of ["data-testid", "data-test-id", "data-test", "name", "aria-label"]) {
      const value = clean(el.getAttribute(key));
      if (value && document.querySelectorAll("[" + key + '="' + CSS.escape(value) + '"]').length === 1)
        return "[" + key + '="' + CSS.escape(value) + '"]';
    }
    return "";
  };

  const path = (el) => {
    const own = anchor(el);
    if (own) return own;
    const parts = [];
    let cur = el;
    for (let guard = 0; cur && cur.nodeType === 1 && guard < 40; guard++) {
      const tag = cur.tagName.toLowerCase();
      if (tag === "body" || tag === "html") {
        parts.unshift("body");
        break;
      }
      const holder = cur.parentElement;
      if (!holder) {
        parts.unshift(tag);
        break;
      }
      const held = anchor(cur);
      if (held) {
        parts.unshift(held);
        break;
      }
      if (cur.id && document.querySelectorAll("#" + CSS.escape(cur.id)).length === 1) {
        parts.unshift("#" + CSS.escape(cur.id));
        break;
      }
      const same = Array.from(holder.children).filter((c) => c.tagName === cur.tagName);
      parts.unshift(same.length > 1 ? tag + ":nth-of-type(" + (same.indexOf(cur) + 1) + ")" : tag);
      cur = holder;
    }
    return parts.join(" > ");
  };

  // A control's name: ARIA and title first, a checkbox's own label, a field's live value (never a bare placeholder), a select's chosen option, a field's own label, and finally its words.
  const name = (el) => {
    for (const key of ["aria-label", "title", "alt"]) {
      const v = clean(el.getAttribute(key));
      if (v) return clip(v);
    }
    const tag = el.tagName.toLowerCase();
    const type = (el.getAttribute("type") || "").toLowerCase();
    if (tag === "input" && (type === "checkbox" || type === "radio")) {
      const label = label_of(el);
      if (label) return label;
    }
    if (tag === "input" || tag === "textarea") {
      const v = clean(el.value);
      if (v) return clip(v);
    }
    if (tag === "select") {
      const option = el.selectedOptions && el.selectedOptions[0];
      const text = option ? clean(option.textContent) : "";
      if (text) return clip(text);
    }
    const labelled = label_of(el);
    if (labelled) return labelled;
    const ph = clean(el.getAttribute("placeholder"));
    if (ph) return clip(ph);
    return clip(clean(el.innerText || el.textContent));
  };

  // The element's kind as one minimal tag: an editable widget reads as input, a link as a, a chosen widget as select, everything else clickable as button.
  const kind = (el) => {
    const tag = el.tagName.toLowerCase();
    if (tag === "select") return "select";
    if (tag === "textarea") return "textarea";
    if (tag === "summary") return "summary";
    if (is_field(el)) return "input";
    if (tag === "a" || role(el) === "link") return "a";
    return "button";
  };

  // A strong control is interactive by its own nature, by an interaction role, or by an explicit handler — not by a cursor alone.
  const strong = (el) => {
    const tag = el.tagName.toLowerCase();
    if (tag === "button" || tag === "select" || tag === "textarea" || tag === "summary") return true;
    if (tag === "input") return (el.getAttribute("type") || "").toLowerCase() !== "hidden";
    if (tag === "a") return el.hasAttribute("href");
    if (el.isContentEditable) return true;
    if (ROLES.includes(role(el))) return true;
    if (el.hasAttribute("aria-haspopup")) return true;
    if (HANDLERS.some((h) => el.hasAttribute(h))) return true;
    const tabindex = el.getAttribute("tabindex");
    return tabindex !== null && tabindex !== "-1";
  };

  // A link to a real address keeps its place in the prose, where its address is the point; a script stub does not.
  const is_link = (el) => {
    if (el.tagName.toLowerCase() !== "a") return false;
    const href = el.getAttribute("href") || "";
    return href !== "" && !href.startsWith("javascript:") && href !== "#";
  };

  // A control is named by a mark the page never had, so its place in the copy is not what finds it.
  const marks = new Map();
  let painted = 0;
  const paint = (el) => {
    let mark = marks.get(el);
    if (mark === undefined) {
      mark = String(painted++);
      marks.set(el, mark);
      el.setAttribute(MARK, mark);
    }
    return mark;
  };

  // The mark survives the copy; a region declared plaintified has no marked twin, so it answers no control.
  const twin_of = (copy, mark) => copy.querySelector("[" + MARK + '="' + mark + '"]');

  // An element declared plaintified is read as its words: the subtree loses every element, block boundaries stay as line breaks, and nothing inside it can be addressed again.
  const words = (el) => {
    const tokens = [];
    const apart = () => {
      const last = tokens[tokens.length - 1];
      if (last !== undefined && last !== null && last !== " ") tokens.push(" ");
    };
    const walk = (node) => {
      for (const kid of Array.from(node.childNodes)) {
        if (kid.nodeType === 3) {
          const text = kid.nodeValue.replace(/\s+/g, " ");
          if (text) tokens.push(text);
        } else if (kid.nodeType === 1) {
          const tag = kid.tagName.toLowerCase();
          if (tag === "script" || tag === "style" || tag === "svg" || tag === "mat-icon") continue;
          if (tag === "br") {
            tokens.push(null);
            continue;
          }
          const block = BREAKS.includes(tag);
          if (block) tokens.push(null);
          else apart();
          walk(kid);
          if (block) tokens.push(null);
        }
      }
    };
    walk(el);
    const kept = [];
    for (const token of tokens) {
      if (token === null) {
        if (kept.length && kept[kept.length - 1] !== null) kept.push(null);
        continue;
      }
      if (token.trim() === "" && (kept.length === 0 || kept[kept.length - 1] === null)) continue;
      kept.push(token);
    }
    while (kept.length && kept[kept.length - 1] === null) kept.pop();
    return kept;
  };

  const tidy = (s) =>
    s
      .replace(/\s+/g, " ")
      .replace(/ ([,;.:!?%)\]}])/g, "$1")
      .replace(/([([{]) /g, "$1")
      .trim();

  const plain = (el) => {
    const lines = [[]];
    for (const token of words(el)) {
      if (token === null) {
        if (lines[lines.length - 1].length) lines.push([]);
      } else {
        lines[lines.length - 1].push(token);
      }
    }
    const out = document.createDocumentFragment();
    let wrote = false;
    for (const tokens of lines) {
      const text = tidy(tokens.join(""));
      if (text === "") continue;
      if (wrote) out.appendChild(document.createElement("br"));
      out.appendChild(document.createTextNode(text));
      wrote = true;
    }
    // A plaintified block ends the line it stood on, so the next block starts on its own.
    out.appendChild(document.createElement("br"));
    // The element stays, stripped of every attribute and of every child element: only its words remain, so it still occupies its place in a row or list.
    for (const attr of Array.from(el.attributes)) el.removeAttribute(attr.name);
    el.replaceChildren(out);
  };

  const roots = [];
  if (SCOPE.length === 0) {
    roots.push({ at: body, drop: [], plain: [] });
  } else {
    for (const part of SCOPE) {
      const found = document.querySelector(part.selector);
      if (found) roots.push({ at: found, drop: part.drop, plain: part.plain });
    }
    // A rule none of whose selectors resolve reads the whole page, so a stale rule never hides one.
    if (roots.length === 0) roots.push({ at: body, drop: [], plain: [] });
  }

  const marked = (el) => el.closest("[" + IGNORE + "]");

  const html = [];
  const items = [];
  let text = 0;
  for (const root of roots) {
    const region = root.at;
    // The global filter runs before the site rule: what no page is read for is neither prose nor a control.
    for (const hit of region.querySelectorAll(GLOBAL)) hit.setAttribute(IGNORE, "1");
    for (const selector of root.drop) {
      for (const hit of region.querySelectorAll(selector)) hit.setAttribute(IGNORE, "1");
    }
    // Nothing hidden reaches the read: a collapsed dropdown or an overlay is not prose, whatever the site calls it.
    for (const hit of region.querySelectorAll("*")) {
      const style = getComputedStyle(hit);
      if (style.display === "none" || style.visibility === "hidden") hit.setAttribute(IGNORE, "1");
    }

    // A plaintified element is its words alone, so nothing inside it is ever offered as a control.
    const PLAIN = root.plain.join(", ");
    const plaintified = (el) => PLAIN !== "" && el.closest(PLAIN) !== null;

    // Strong controls stand on their own; a plain pointer element earns a place only when it is neither inside nor around another interactive element.
    const strongs = [];
    const weaks = [];
    for (const el of region.querySelectorAll("*")) {
      if (marked(el) || plaintified(el) || is_link(el)) continue;
      if (strong(el)) {
        strongs.push(el);
      } else if (getComputedStyle(el).cursor === "pointer" && !el.closest(NATIVE) && !el.querySelector(NATIVE)) {
        weaks.push(el);
      }
    }
    const is_strong = new Set(strongs);
    // One control per widget: a bare pointer shell yields to any widget it nests with, and nested widgets answer with the innermost.
    const all = strongs.concat(weaks);
    const kept = all.filter((one) => {
      if (is_strong.has(one)) return !strongs.some((other) => other !== one && one.contains(other));
      return (
        !all.some((other) => other !== one && is_strong.has(other) && (one.contains(other) || other.contains(one))) &&
        !weaks.some((other) => other !== one && one.contains(other))
      );
    });
    for (const el of kept) paint(el);

    const copy = region.cloneNode(true);
    for (const hit of copy.querySelectorAll("[" + IGNORE + "]")) hit.remove();
    for (const selector of root.plain) {
      for (const hit of copy.querySelectorAll(selector)) plain(hit);
    }

    // The body is what the page holds whether or not its controls are offered apart.
    text += clean(copy.innerText).length;

    const answers = [];
    for (const el of kept) {
      const twin = twin_of(copy, marks.get(el));
      if (!twin) continue;
      // A control with no name and no words is furniture, not something to offer; it leaves the page with its icon.
      const label = name(el);
      if (label === "") {
        twin.remove();
        continue;
      }
      answers.push({ select: path(el), kind: kind(el), name: label });
      // Every other control stands in the answer list alone; its raw tags and words do not echo into the prose.
      twin.remove();
    }
    items.push(...answers);

    for (const el of copy.querySelectorAll("[" + MARK + "]")) el.removeAttribute(MARK);
    html.push(copy.outerHTML);
  }

  for (const el of marks.keys()) el.removeAttribute(MARK);
  for (const el of document.querySelectorAll("[" + IGNORE + "]")) el.removeAttribute(IGNORE);
  return JSON.stringify({ text: text, html: html.join("\n"), items: items });
};
