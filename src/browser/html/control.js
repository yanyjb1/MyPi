(() => {
  const body = document.body;
  if (!body) return JSON.stringify({ text: 0, html: '', items: [] });
  const SCOPE = %SCOPE%;
  const FILTER = %FILTER%;
  const GLOBAL = FILTER.tags.concat(FILTER.classes.map(token => '.' + CSS.escape(token))).join(', ');
  const MARK = 'data-mypi-at';
  const IGNORE = 'data-mypi-ignore';
  const BREAKS = ['p', 'div', 'li', 'tr', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'section',
                  'table', 'dd', 'dt', 'td', 'th', 'blockquote', 'pre'];
  // Attributes a page hangs its own interaction on, whatever the element is.
  const HANDLERS = ['onclick', 'onmousedown', 'onmouseup', 'onpointerdown', 'onkeydown', 'onchange'];
  // The interactive elements a plain pointer style must never carve out of: their words are their parent's.
  const NATIVE = 'a[href],button,select,textarea,summary,input';
  const clean = s => (s || '').replace(/\s+/g, ' ').trim();
  const clip = s => (s.length > 60 ? s.slice(0, 60) + '…' : s);

  const path = el => {
    const parts = [];
    let cur = el;
    for (let guard = 0; cur && cur.nodeType === 1 && guard < 40; guard++) {
      const tag = cur.tagName.toLowerCase();
      if (cur.id) {
        parts.unshift('#' + CSS.escape(cur.id));
        if (document.querySelectorAll('#' + CSS.escape(cur.id)).length === 1) break;
      }
      if (tag === 'body' || tag === 'html') { parts.unshift('body'); break; }
      const holder = cur.parentElement;
      if (!holder) { parts.unshift(tag); break; }
      const same = Array.from(holder.children).filter(c => c.tagName === cur.tagName);
      parts.unshift(same.length > 1 ? tag + ':nth-of-type(' + (same.indexOf(cur) + 1) + ')' : tag);
      cur = holder;
    }
    return parts.join(' > ');
  };

  // A control's name: ARIA and title first, then a field's live value (never a bare placeholder), a checkbox's own label, a select's chosen option, and finally its words.
  const name = el => {
    for (const key of ['aria-label', 'title', 'alt']) {
      const v = clean(el.getAttribute(key));
      if (v) return clip(v);
    }
    const tag = el.tagName.toLowerCase();
    const type = (el.getAttribute('type') || '').toLowerCase();
    if (tag === 'input' && (type === 'checkbox' || type === 'radio')) {
      const label = (el.id && document.querySelector('label[for="' + CSS.escape(el.id) + '"]')) || el.closest('label');
      const text = label ? clean(label.innerText || label.textContent) : '';
      if (text) return clip(text);
    }
    if (tag === 'input' || tag === 'textarea') {
      const v = clean(el.value);
      if (v) return clip(v);
    }
    if (tag === 'select') {
      const option = el.selectedOptions && el.selectedOptions[0];
      const text = option ? clean(option.textContent) : '';
      if (text) return clip(text);
    }
    const ph = clean(el.getAttribute('placeholder'));
    if (ph) return clip(ph);
    return clip(clean(el.innerText || el.textContent));
  };

  // The element's kind as one minimal tag, from its own semantics alone.
  const kind = el => {
    const tag = el.tagName.toLowerCase();
    if (tag === 'a') return 'a';
    if (tag === 'select') return 'select';
    if (tag === 'textarea') return 'textarea';
    if (tag === 'summary') return 'summary';
    if (tag === 'input') {
      const type = (el.getAttribute('type') || 'text').toLowerCase();
      return ['submit', 'button', 'reset', 'image'].includes(type) ? 'button' : 'input';
    }
    return 'button';
  };

  // A strong control is interactive by its own nature or by an explicit handler, not by a cursor alone.
  const strong = el => {
    const tag = el.tagName.toLowerCase();
    if (tag === 'button' || tag === 'select' || tag === 'textarea' || tag === 'summary') return true;
    if (tag === 'input') return (el.getAttribute('type') || '').toLowerCase() !== 'hidden';
    if (tag === 'a') return el.hasAttribute('href');
    if (el.isContentEditable) return true;
    if (el.hasAttribute('aria-haspopup')) return true;
    if (HANDLERS.some(h => el.hasAttribute(h))) return true;
    const tabindex = el.getAttribute('tabindex');
    return tabindex !== null && tabindex !== '-1';
  };

  // A link to a real address keeps its place in the prose, where its address is the point; a script stub does not.
  const is_link = el => {
    if (el.tagName.toLowerCase() !== 'a') return false;
    const href = el.getAttribute('href') || '';
    return href !== '' && !href.startsWith('javascript:') && href !== '#';
  };

  // A control is named by a mark the page never had, so its place in the copy is not what finds it.
  const marks = new Map();
  let painted = 0;
  const paint = el => {
    let mark = marks.get(el);
    if (mark === undefined) {
      mark = String(painted++);
      marks.set(el, mark);
      el.setAttribute(MARK, mark);
    }
    return mark;
  };

  // The mark survives the copy; a region declared plaintified has no marked twin, so it answers no control.
  const twin_of = (copy, mark) => copy.querySelector('[' + MARK + '="' + mark + '"]');

  // An element declared plaintified is read as its words: the subtree loses every element, block boundaries stay as line breaks, and nothing inside it can be addressed again.
  const words = el => {
    const tokens = [];
    const apart = () => {
      const last = tokens[tokens.length - 1];
      if (last !== undefined && last !== null && last !== ' ') tokens.push(' ');
    };
    const walk = node => {
      for (const kid of Array.from(node.childNodes)) {
        if (kid.nodeType === 3) {
          const text = kid.nodeValue.replace(/\s+/g, ' ');
          if (text) tokens.push(text);
        } else if (kid.nodeType === 1) {
          const tag = kid.tagName.toLowerCase();
          if (tag === 'script' || tag === 'style' || tag === 'svg' || tag === 'mat-icon') continue;
          if (tag === 'br') { tokens.push(null); continue; }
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
      if (token.trim() === '' && (kept.length === 0 || kept[kept.length - 1] === null)) continue;
      kept.push(token);
    }
    while (kept.length && kept[kept.length - 1] === null) kept.pop();
    return kept;
  };

  const tidy = s => s.replace(/\s+/g, ' ')
    .replace(/ ([,;.:!?%)\]}])/g, '$1')
    .replace(/([(\[{]) /g, '$1')
    .trim();

  const plain = el => {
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
      const text = tidy(tokens.join(''));
      if (text === '') continue;
      if (wrote) out.appendChild(document.createElement('br'));
      out.appendChild(document.createTextNode(text));
      wrote = true;
    }
    // A plaintified block ends the line it stood on, so the next block starts on its own.
    out.appendChild(document.createElement('br'));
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

  const marked = el => el.closest('[' + IGNORE + ']');

  const html = [];
  const items = [];
  let text = 0;
  for (const root of roots) {
    const region = root.at;
    // The global filter runs before the site rule: what no page is read for is neither prose nor a control.
    for (const hit of region.querySelectorAll(GLOBAL)) hit.setAttribute(IGNORE, '1');
    for (const selector of root.drop) {
      for (const hit of region.querySelectorAll(selector)) hit.setAttribute(IGNORE, '1');
    }
    // Nothing hidden reaches the read: a collapsed dropdown or an overlay is not prose, whatever the site calls it.
    for (const hit of region.querySelectorAll('*')) {
      const style = getComputedStyle(hit);
      if (style.display === 'none' || style.visibility === 'hidden') hit.setAttribute(IGNORE, '1');
    }

    // A plaintified element is its words alone, so nothing inside it is ever offered as a control.
    const PLAIN = root.plain.join(', ');
    const plaintified = el => PLAIN !== '' && el.closest(PLAIN) !== null;

    // Strong controls stand on their own; a plain pointer element earns a place only when it is neither inside nor around another interactive element.
    const strongs = [];
    const weaks = [];
    for (const el of region.querySelectorAll('*')) {
      if (marked(el) || plaintified(el) || is_link(el)) continue;
      if (strong(el)) {
        strongs.push(el);
      } else if (getComputedStyle(el).cursor === 'pointer' && !el.closest(NATIVE) && !el.querySelector(NATIVE)) {
        weaks.push(el);
      }
    }
    const is_strong = new Set(strongs);
    // One control per widget: an outer candidate yields to an inner one, but a real widget never yields to a bare pointer shell.
    const all = strongs.concat(weaks);
    const kept = all.filter(one =>
      !all.some(other => other !== one && one.contains(other) && (is_strong.has(other) || !is_strong.has(one)))
    );
    for (const el of kept) paint(el);

    const copy = region.cloneNode(true);
    for (const hit of copy.querySelectorAll('[' + IGNORE + ']')) hit.remove();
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
      if (label === '') {
        twin.remove();
        continue;
      }
      answers.push({ select: path(el), kind: kind(el), name: label });
      // Every other control stands in the answer list alone; its raw tags and words do not echo into the prose.
      twin.remove();
    }
    items.push(...answers);

    for (const el of copy.querySelectorAll('[' + MARK + ']')) el.removeAttribute(MARK);
    html.push(copy.outerHTML);
  }

  for (const el of marks.keys()) el.removeAttribute(MARK);
  for (const el of document.querySelectorAll('[' + IGNORE + ']')) el.removeAttribute(IGNORE);
  return JSON.stringify({ text: text, html: html.join('\n'), items: items });
})()
