// The page's two global shortcuts, read from keymaps.json so a reader may rebind them without touching the code.

// What a missing or unreadable file falls back to: the two the page shipped with.
const DEFAULTS = {
  tools: { ctrl: true, alt: true, shift: false, meta: false, key: "o" },
  think: { ctrl: true, alt: true, shift: false, meta: false, key: "t" },
};

// One binding as the file writes it, with every modifier told apart and the key made case-blind.
function norm(one) {
  return {
    ctrl: Boolean(one && one.ctrl),
    alt: Boolean(one && one.alt),
    shift: Boolean(one && one.shift),
    meta: Boolean(one && one.meta),
    key: String((one && one.key) || "").toLowerCase(),
  };
}

// Whether a key event is this binding, modifiers and all.
function hit(one, event) {
  return (
    event.ctrlKey === one.ctrl &&
    event.altKey === one.alt &&
    event.shiftKey === one.shift &&
    event.metaKey === one.meta &&
    String(event.key).toLowerCase() === one.key
  );
}

// The bindings in force, from the file if it reads and the defaults otherwise.
export async function load() {
  let said = DEFAULTS;
  try {
    const answer = await fetch("/keymaps.json", { cache: "no-store" });
    if (answer.ok) {
      const raw = await answer.json();
      said = { tools: raw.tools || DEFAULTS.tools, think: raw.think || DEFAULTS.think };
    }
  } catch {
    // A page served without the file keeps the defaults; nothing else is lost.
  }
  return { tools: norm(said.tools), think: norm(said.think) };
}

// One listener for both shortcuts: each flips its own fold and nothing else.
export function wire(bindings, on) {
  document.addEventListener("keydown", (event) => {
    if (hit(bindings.tools, event)) {
      event.preventDefault();
      on.tools();
    } else if (hit(bindings.think, event)) {
      event.preventDefault();
      on.think();
    }
  });
}
