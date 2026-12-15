// Block cache management for the single turn axis: height estimation for unmeasured slots, edge prefetching,
// jump ranges, and LRU block eviction.

const MARGIN = 32;
const QUOTA = 256;
const RADIUS = 8;

const EST_COMPACT = 76;
const EST_BLOCK = 72;
const EST_MIN = 96;

export function weigh(round) {
  let count = 0;
  for (const [s, e] of (round && round.ranges) || []) count += e - s + 1;
  if (count > 0) return count;
  if (round && round.items && round.items.length) return round.items.length;
  return 1;
}

export function heightOf(round) {
  if (round && round.height > 0) return round.height;
  if (round && round.compact) return EST_COMPACT;
  return Math.max(EST_MIN, weigh(round) * EST_BLOCK);
}

function indexOf(held, turn) {
  return held.structure.findIndex((round) => round.turn === turn);
}

// Ranges to prefetch just beyond a given index along the axis.
export function prefetchNeeded(held, side, anchorTurn) {
  const list = (held && held.structure) || [];
  if (!list.length) return [];
  const at = anchorTurn != null ? indexOf(held, anchorTurn) : list.length - 1;
  const base = at < 0 ? list.length - 1 : at;
  const needed = [];
  let contiguous = 0;
  const top = side === "top";
  const from = top ? base - 1 : base + 1;
  const to = top ? 0 : list.length - 1;
  const step = top ? -1 : 1;
  for (let i = from; top ? i >= to : i <= to; i += step) {
    if (contiguous >= MARGIN) break;
    const ranges = list[i].ranges || [];
    const order = top ? [...ranges].reverse() : ranges;
    for (const [start, end] of order) {
      if (contiguous >= MARGIN) break;
      const bLo = top ? end : start;
      const bHi = top ? start : end;
      let missing = false;
      for (let b = bLo; top ? b >= bHi : b <= bHi; b += top ? -1 : 1) {
        if (contiguous >= MARGIN) break;
        if (held.blocks.has(b)) contiguous += 1;
        else missing = true;
      }
      if (missing) needed.push([start, end]);
    }
  }
  return needed;
}

// Ranges around a jump target turn.
export function jumpRanges(held, turn) {
  const at = indexOf(held, turn);
  if (at < 0) return [];
  const first = (held.structure[at].ranges || [])[0];
  const centre = first ? first[0] : 0;
  const lo = Math.max(0, centre - RADIUS);
  const hi = centre + RADIUS;
  const needed = [];
  for (let i = Math.max(0, at - 4); i <= Math.min(held.structure.length - 1, at + 4); i += 1) {
    for (const [start, end] of held.structure[i].ranges || []) {
      if (start > hi || end < lo) continue;
      for (let b = Math.max(start, lo); b <= Math.min(end, hi); b += 1) {
        if (held.blocks.has(b)) continue;
        needed.push([start, end]);
        break;
      }
    }
  }
  return needed;
}

function ids(ranges) {
  const out = [];
  for (const [start, end] of ranges || []) {
    for (let b = start; b <= end; b += 1) out.push(b);
  }
  return out;
}

// Evict settled blocks past the quota, never dropping blocks belonging to currently materialized turns.
export function trim(held) {
  if (held.blocks.size <= QUOTA) return;
  const list = held.structure || [];
  if (!list.length) return;
  const kept = new Set();
  for (const round of list) {
    const node = held.mounted.get(round.turn);
    if (node && node.dataset.state === "ready") {
      for (const b of ids(round.ranges)) kept.add(b);
    }
  }
  const drop = [];
  for (const round of list) {
    const time = round.seenAt || 0;
    for (const b of ids(round.ranges)) {
      if (kept.has(b) || !held.blocks.has(b)) continue;
      drop.push({ id: b, time });
    }
  }
  drop.sort((a, b) => a.time - b.time);
  let left = held.blocks.size - QUOTA;
  for (const one of drop) {
    if (left <= 0) break;
    held.blocks.delete(one.id);
    left -= 1;
  }
}

// Whether every stored block a round owns is already in memory.
export function loaded(held, round) {
  for (const [lo, hi] of (round && round.ranges) || []) {
    for (let id = lo; id <= hi; id += 1) if (!held.blocks.has(id)) return false;
  }
  return true;
}
