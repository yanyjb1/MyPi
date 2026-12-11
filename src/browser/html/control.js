(SCOPE, FILTER) => {
  const body = document.body;
  if (!body) return JSON.stringify({ text: 0, html: "", items: [] });
  const GLOBAL = FILTER.tags.concat(FILTER.classes.map((token) => "." + CSS.escape(token))).join(", ");
  const MARK = "data-mypi-at";
  const IGNORE = "data-mypi-ignore";
  const PLAIN_MARK = "data-mypi-plain";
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
  // Atomic interactive tags/roles whose interior spans/icons are just styling, not separate controls.
  const ATOMIC_ROLES = new Set([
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
  ]);
  const clean = (s) => (s || "").replace(/\s+/g, " ").trim();
  const clip = (s) => (s.length > 60 ? s.slice(0, 60) + "…" : s);

  // Safe selector helpers so one malformed site-rule selector never breaks the whole scan.
  const safe_query = (root, selector) => {
    if (!selector) return [];
    try {
      return Array.from(root.querySelectorAll(selector));
    } catch (_) {
      return [];
    }
  };
  const safe_matches = (el, selector) => {
    if (!selector || !el || el.nodeType !== 1) return false;
    try {
      return el.matches(selector);
    } catch (_) {
      return false;
    }
  };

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
  const is_disabled = (el) => el.disabled === true || el.getAttribute("aria-disabled") === "true";
  const has_box = (el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0;
  };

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
    const tied = el.id && safe_query(document, 'label[for="' + escape_attr(el.id) + '"]')[0];
    const wrap = tied || el.closest("label");
    return wrap ? clip(clean(wrap.innerText || wrap.textContent)) : "";
  };

  // Escape a raw attribute value for a CSS double-quoted string [key="value"].
  const escape_attr = (s) =>
    s.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\r/g, "").replace(/\n/g, "\\A ");

  // A name a page hangs on one element and nowhere else: the first stable attribute whose exact value finds this one element alone.
  const anchor = (el) => {
    for (const key of ["data-testid", "data-test-id", "data-test", "name", "aria-label"]) {
      const raw = el.getAttribute(key);
      if (raw && raw.trim() !== "") {
        const sel = "[" + key + '="' + escape_attr(raw) + '"]';
        const hits = safe_query(document, sel);
        if (hits.length === 1 && hits[0] === el) return sel;
      }
    }
    return "";
  };

  const structural_path = (el) => {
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
      if (cur !== el) {
        const held = anchor(cur);
        if (held) {
          parts.unshift(held);
          break;
        }
      }
      if (cur.id) {
        const id_sel = "#" + CSS.escape(cur.id);
        const hits = safe_query(document, id_sel);
        if (hits.length === 1 && hits[0] === cur) {
          parts.unshift(id_sel);
          break;
        }
      }
      const same = Array.from(holder.children).filter((c) => c.tagName === cur.tagName);
      parts.unshift(same.length > 1 ? tag + ":nth-of-type(" + (same.indexOf(cur) + 1) + ")" : tag);
      cur = holder;
    }
    return parts.join(" > ");
  };

  // Build a CSS selector that resolves directly to `el` via document.querySelector for click/fill actions.
  const path = (el) => {
    const own = anchor(el);
    if (own) return own;
    const sel = structural_path(el);
    try {
      if (document.querySelector(sel) === el) return sel;
    } catch (_) {}
    // Fallback without shortcut anchors if an ancestor shortcut failed to match uniquely.
    const parts = [];
    let cur = el;
    for (let guard = 0; cur && cur.nodeType === 1 && guard < 60; guard++) {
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
      const same = Array.from(holder.children).filter((c) => c.tagName === cur.tagName);
      parts.unshift(same.length > 1 ? tag + ":nth-of-type(" + (same.indexOf(cur) + 1) + ")" : tag);
      cur = holder;
    }
    return parts.join(" > ");
  };

  // A private-use character is an icon glyph, not a word: a name made of nothing else is no name at all.
  const GLYPHS = /[\uE000-\uF8FF]/g;
  const usable = (s) => {
    const t = clean((s || "").replace(GLYPHS, " "));
    return /[\p{L}\p{N}]/u.test(t) ? clip(t) : "";
  };

  // A control's name: ARIA and title first, a checkbox's own label, a field's live value, a select's chosen option, a field's own label, placeholder, visible text (excluding dropped/plaintified/script/svg subtrees), and finally descendant icon labels.
  const name = (el, gone) => {
    const labelledby = (el.getAttribute("aria-labelledby") || "").trim();
    if (labelledby) {
      const parts = labelledby
        .split(/\s+/)
        .map((id) => {
          const ref = document.getElementById(id);
          return ref && !gone(ref) ? ref.innerText || ref.textContent || "" : "";
        })
        .join(" ");
      const v = usable(parts);
      if (v) return v;
    }
    // aria-label is the page's own spoken name for a control, whatever its markup wraps.
    const aria = usable(el.getAttribute("aria-label"));
    if (aria) return aria;
    const tag = el.tagName.toLowerCase();
    const type = (el.getAttribute("type") || "").toLowerCase();
    if (tag === "input" && (type === "checkbox" || type === "radio")) {
      const label = usable(label_of(el));
      if (label) return label;
    }
    // A checkbox's value is a form code, not a name; only typed fields speak their value.
    if ((tag === "input" && type !== "checkbox" && type !== "radio") || tag === "textarea") {
      const v = usable(el.value);
      if (v) return v;
    }
    if (tag === "select") {
      const option = el.selectedOptions && el.selectedOptions[0];
      const text = option ? usable(option.textContent) : "";
      if (text) return text;
    }
    // A control is named by the words it wraps; only one that wraps no words leans on its hints.
    const said = [];
    const speak = (node) => {
      for (const kid of Array.from(node.childNodes)) {
        if (kid.nodeType === 3) {
          said.push(kid.nodeValue);
        } else if (kid.nodeType === 1) {
          const ktag = kid.tagName.toLowerCase();
          if (ktag === "script" || ktag === "style" || ktag === "svg" || ktag === "noscript" || ktag === "template")
            continue;
          if (!gone(kid)) speak(kid);
        }
      }
    };
    speak(el);
    const spoken = usable(said.join(" "));
    if (spoken) return spoken;
    // Title and alt are last-resort hints, read only when nothing a person sees names the control.
    for (const key of ["title", "alt"]) {
      const v = usable(el.getAttribute(key));
      if (v) return v;
    }
    const labelled = usable(label_of(el));
    if (labelled) return labelled;
    const ph = usable(el.getAttribute("placeholder"));
    if (ph) return ph;
    // Fallback for icon-only buttons where aria-label/title sits on an inner <svg> or <i>.
    for (const desc of el.querySelectorAll("[aria-label], [title], [alt]")) {
      if (gone(desc)) continue;
      for (const key of ["aria-label", "title", "alt"]) {
        const v = usable(desc.getAttribute(key));
        if (v) return v;
      }
    }
    return "";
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
    if (el.isContentEditable) return !el.parentElement || !el.parentElement.isContentEditable;
    if (ROLES.includes(role(el))) return true;
    if (el.hasAttribute("aria-haspopup")) return true;
    if (HANDLERS.some((h) => el.hasAttribute(h))) return true;
    const tabindex = el.getAttribute("tabindex");
    return tabindex !== null && tabindex !== "-1";
  };

  // Whether `el` is an atomic interactive element whose inner styling spans/icons shouldn't be split out as weak controls.
  const is_atomic_control = (el) => {
    const tag = el.tagName.toLowerCase();
    if (tag === "button" || tag === "a" || tag === "summary" || tag === "select" || tag === "textarea" || tag === "input" || tag === "label")
      return true;
    return ATOMIC_ROLES.has(role(el));
  };

  // Whether a <label> acts as a fallback control for a hidden/unclickable input (e.g. custom checkbox/radio/file).
  const is_fallback_label = (el, gone) => {
    if (el.tagName.toLowerCase() !== "label") return false;
    const for_id = el.getAttribute("for");
    const target = for_id ? document.getElementById(for_id) : el.querySelector("input, select, textarea");
    if (!target) return false;
    return gone(target) || !has_box(target);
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
    // A plaintified block ends the line it stood on, so the next block starts on its own; an inline one leaves the sentence it sits in running.
    if (BREAKS.includes(el.tagName.toLowerCase())) out.appendChild(document.createElement("br"));
    // The element stays, stripped of every attribute and of every child element: only its words remain, so it still occupies its place in a row or list.
    for (const attr of Array.from(el.attributes)) el.removeAttribute(attr.name);
    el.replaceChildren(out);
  };

  const roots = [];
  if (SCOPE.length === 0) {
    roots.push({ at: body, drop: [], plain: [] });
  } else {
    for (const part of SCOPE) {
      const found = safe_query(document, part.selector)[0];
      if (found) roots.push({ at: found, drop: part.drop, plain: part.plain });
    }
    // A rule none of whose selectors resolve reads the whole page, so a stale rule never hides one.
    if (roots.length === 0) roots.push({ at: body, drop: [], plain: [] });
  }

  const marked = (el) => el.closest("[" + IGNORE + "]") !== null;
  const plaintified = (el) => el.closest("[" + PLAIN_MARK + "]") !== null;
  // What a control may neither speak nor claim: anything ignored, and anything plaintified.
  const gone = (el) => marked(el) || plaintified(el);

  const html = [];
  const items = [];
  let text = 0;
  for (const root of roots) {
    const region = root.at;
    try {
      // Mark ignored subtrees: global filter, site-rule drop (including region itself if matched), and hidden/inert elements.
      if (safe_matches(region, GLOBAL) || root.drop.some((sel) => safe_matches(region, sel))) {
        continue;
      }
      for (const hit of safe_query(region, GLOBAL)) hit.setAttribute(IGNORE, "1");
      for (const selector of root.drop) {
        for (const hit of safe_query(region, selector)) hit.setAttribute(IGNORE, "1");
      }
      for (const hit of region.querySelectorAll("*")) {
        if (hit.hasAttribute("hidden") || hit.hasAttribute("inert") || hit.getAttribute("aria-hidden") === "true") {
          hit.setAttribute(IGNORE, "1");
          continue;
        }
        const style = getComputedStyle(hit);
        if (style.display === "none" || style.visibility === "hidden") hit.setAttribute(IGNORE, "1");
      }

      // Mark plaintified subtrees on the live region so both control discovery and name() exclude them reliably.
      if (root.plain.some((sel) => safe_matches(region, sel))) {
        region.setAttribute(PLAIN_MARK, "1");
      }
      for (const selector of root.plain) {
        for (const hit of safe_query(region, selector)) hit.setAttribute(PLAIN_MARK, "1");
      }

      const strongs = [];
      const weaks = [];
      for (const el of region.querySelectorAll("*")) {
        if (gone(el) || is_disabled(el)) continue;
        const tag = el.tagName.toLowerCase();
        if (tag === "script" || tag === "style" || tag === "noscript" || tag === "template") continue;
        if (el.closest("svg") && tag !== "svg") continue;
        if (!has_box(el)) continue;

        if (strong(el) || is_fallback_label(el, gone)) {
          strongs.push(el);
        } else if (getComputedStyle(el).cursor === "pointer") {
          // Ignore styling children inside an atomic control (e.g., <span> inside <button> or <a>).
          let inside_atomic = false;
          let cur = el.parentElement;
          while (cur && cur !== region.parentElement) {
            if (is_atomic_control(cur)) {
              inside_atomic = true;
              break;
            }
            cur = cur.parentElement;
          }
          if (!inside_atomic) weaks.push(el);
        }
      }

      const candidates = strongs.concat(weaks);
      const is_strong = new Set(strongs);

      // Keep nested controls separate when an outer group/container is also clickable,
      // while dropping pure tabindex="0" focus wrappers and single-child pointer shells that add no extra meaning.
      const kept = candidates.filter((one) => {
        const inner = candidates.filter((other) => other !== one && one.contains(other));
        if (inner.length === 0) return true;
        if (is_strong.has(one)) {
          // A container with only tabindex (no click handler, no role, no pointer cursor, not native) wrapping inner strong controls is just a focus group.
          const tag = one.tagName.toLowerCase();
          const has_native =
            tag === "button" || tag === "a" || tag === "select" || tag === "textarea" || tag === "summary" || tag === "input" || tag === "label";
          const has_click =
            has_native ||
            ROLES.includes(role(one)) ||
            one.hasAttribute("aria-haspopup") ||
            HANDLERS.some((h) => one.hasAttribute(h)) ||
            getComputedStyle(one).cursor === "pointer";
          if (!has_click && inner.some((c) => is_strong.has(c))) return false;
          return true;
        }
        // Weak pointer wrapper: if it wraps multiple controls or has its own label beyond a single child, keep it separate; otherwise drop the shell.
        if (inner.length === 1 && clean(one.innerText) === clean(inner[0].innerText)) return false;
        return true;
      });

      for (const el of kept) paint(el);

      const copy = region.cloneNode(true);
      for (const hit of copy.querySelectorAll("[" + IGNORE + "]")) hit.remove();
      for (const selector of root.plain) {
        for (const hit of safe_query(copy, selector)) plain(hit);
      }

      // The body is what the page holds whether or not its controls are offered apart.
      text += clean(copy.innerText).length;

      const has_inner_kept = (el) => kept.some((other) => other !== el && el.contains(other));
      const to_remove = [];
      const to_replace = [];

      for (const el of kept) {
        const twin = twin_of(copy, marks.get(el));
        if (!twin) continue;
        const label = name(el, gone);
        if (label === "") {
          if (!has_inner_kept(el)) to_remove.push(twin);
          continue;
        }
        const k = kind(el);
        items.push({ select: path(el), kind: k, name: label });
        if (has_inner_kept(el)) continue;

        const tag = el.tagName.toLowerCase();
        const href = tag === "a" ? el.getAttribute("href") || "" : "";
        const real_link = tag === "a" && href !== "" && !href.startsWith("javascript:") && href !== "#";
        if (real_link) continue;

        const clean_node = document.createElement(k);
        if (k === "input") {
          clean_node.setAttribute("data-mypi-label", label);
        } else {
          clean_node.textContent = label;
        }
        to_replace.push([twin, clean_node]);
      }

      for (const [twin, clean_node] of to_replace) {
        if (twin.parentNode) twin.replaceWith(clean_node);
      }
      for (const twin of to_remove) {
        if (twin.parentNode) twin.remove();
      }
      for (const el of copy.querySelectorAll("[" + MARK + "], [" + PLAIN_MARK + "]")) {
        el.removeAttribute(MARK);
        el.removeAttribute(PLAIN_MARK);
      }
      html.push(copy.outerHTML);
    } finally {
      for (const el of document.querySelectorAll("[" + IGNORE + "]")) el.removeAttribute(IGNORE);
      for (const el of document.querySelectorAll("[" + PLAIN_MARK + "]")) el.removeAttribute(PLAIN_MARK);
    }
  }

  for (const el of marks.keys()) el.removeAttribute(MARK);
  return JSON.stringify({ text: text, html: html.join("\n"), items: items });
};
