// The numbers, the one-line cuts, and the words a block says: what a bill prints, how long a call took, how much of a
// word a row has room for, and where a block keeps its text. Nothing here knows a region or builds a node.

export const oneLine = (text) =>
  String(text ?? "")
    .replace(/\s+/g, " ")
    .trim();

export function short(text, limit) {
  const said = oneLine(text);
  if (said.length <= limit) return said;
  return said.slice(0, limit - 1) + "…";
}

export const isHttpUrl = (url) => /^https?:\/\//i.test(url || "");
export const stripProto = (url) => String(url || "").replace(/^https?:\/\//i, "");

export function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function tokens(count) {
  const value = Number(count) || 0;
  if (value >= 1_000_000) return (value / 1_000_000).toFixed(1) + "M";
  if (value >= 1_000) return Math.round(value / 1_000) + "k";
  return String(value);
}

// The compaction banner's figure: one decimal and a capital suffix, marking an estimate with a leading tilde.
export function tally(count, estimate = false) {
  const value = Number(count) || 0;
  const scale = [
    [1_000_000_000_000, "T"],
    [1_000_000_000, "B"],
    [1_000_000, "M"],
    [1_000, "K"],
  ];
  let said = String(value);
  for (const [size, suffix] of scale) {
    if (value >= size) {
      said = (value / size).toFixed(1) + suffix;
      break;
    }
  }
  return (estimate ? "~" : "") + said;
}

export function money(value, currency = "cny") {
  const amount = Number(value) || 0;
  if (!amount) return "";
  return (currency === "usd" ? "$" : "¥") + amount.toFixed(amount < 0.01 ? 4 : 2);
}

export function elapsed(ms) {
  const span = Number(ms) || 0;
  if (!span) return "";
  if (span < 1000) return span + "ms";
  if (span < 60_000) return (span / 1000).toFixed(1) + "s";
  return Math.floor(span / 60_000) + "m" + Math.round((span % 60_000) / 1000) + "s";
}

// A tool result said as one word: its text, whatever shape the row put it in.
export function resultText(result) {
  if (result == null) return "";
  if (typeof result === "string") return result;
  if (typeof result !== "object") return String(result);
  const said = result;
  if (typeof said.text === "string") return said.text;
  if (typeof said.output === "string") return said.output;
  if (typeof said.stdout === "string") return said.stdout;
  if (typeof said.summary === "string") return said.summary;
  try {
    return JSON.stringify(said, null, 2);
  } catch {
    return "";
  }
}

// A block's own words: the body, whichever field the row put it in.
export const blockText = (block) => block.content || block.text || "";

// A block's words with whatever a wrapper set before them: what a jump list and a round's echo repeat.
export const spokenText = (block) => String(block.prefix || "") + blockText(block);
