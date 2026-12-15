// Client-side branch fork parser: turns the flat `branches` array from `call/init` into per-block `< x / y >` switchers.

// Expand one branch's linear structure into an ordered array of block ids, recording every round's opening block.
function blockIdsOf(branch, roundStarts) {
  const out = [];
  for (const round of branch.structure || []) {
    let first = true;
    for (const [lo, hi] of round.ranges || []) {
      for (let id = lo; id <= hi; id += 1) {
        if (first) {
          if (roundStarts) roundStarts.add(id);
          first = false;
        }
        out.push(id);
      }
    }
  }
  return out;
}

// Pick the more recently active branch between two candidates.
function newer(a, b) {
  if (!a) return b;
  if (!b) return a;
  const ta = a.last_ts || "";
  const tb = b.last_ts || "";
  if (tb !== ta) return tb > ta ? b : a;
  return b.id > a.id ? b : a;
}

const cache = new WeakMap();

// Compute a map `blockId -> { index, total, prev, next }` for every fork along the active branch's path.
export function forksOf(held) {
  const list = held && Array.isArray(held.branches) ? held.branches : [];
  if (list.length <= 1) return new Map();
  const cached = cache.get(list);
  if (cached && cached.id === held.id) return cached.map;

  const result = new Map();
  const sorted = [...list].sort((a, b) => a.id - b.id);
  const root = { block: null, children: new Map(), best: null };
  const roundStarts = new Set();
  let currentSeq = null;

  for (const branch of sorted) {
    const seq = blockIdsOf(branch, roundStarts);
    if (branch.id === held.id) currentSeq = seq;
    let cur = root;
    cur.best = newer(cur.best, branch);
    for (const id of seq) {
      let next = cur.children.get(id);
      if (!next) {
        next = { block: id, children: new Map(), best: branch };
        cur.children.set(id, next);
      } else {
        next.best = newer(next.best, branch);
      }
      cur = next;
    }
  }

  if (!currentSeq) {
    cache.set(list, { id: held.id, map: result });
    return result;
  }

  let cur = root;
  for (const id of currentSeq) {
    const siblings = [...cur.children.values()].sort((a, b) => a.block - b.block);
    const next = cur.children.get(id);
    if (!next) break;
    if (siblings.length > 1) {
      const index = siblings.indexOf(next);
      const total = siblings.length;
      const prev = index > 0 ? siblings[index - 1].best.id : null;
      const nextId = index + 1 < total ? siblings[index + 1].best.id : null;
      // Round-boundary forks hang on the diverging round's opening block; mid-round forks hang on the last shared block so the switcher stays pinned across branches.
      const midRound = cur.block != null && siblings.some((child) => !roundStarts.has(child.block));
      const anchor = midRound && !result.has(cur.block) ? cur.block : id;
      result.set(anchor, { index, total, prev, next: nextId });
    }
    cur = next;
  }
  cache.set(list, { id: held.id, map: result });
  return result;
}

// For an empty-history root-fork branch, return a switcher back to sibling branches.
export function emptyRootFork(held) {
  const list = held && Array.isArray(held.branches) ? held.branches : [];
  if (list.length <= 1) return null;
  const sorted = [...list].sort((a, b) => a.id - b.id);
  const index = sorted.findIndex((b) => b.id === held.id);
  if (index < 0) return null;
  const total = sorted.length;
  return {
    index,
    total,
    prev: index > 0 ? sorted[index - 1].id : null,
    next: index + 1 < total ? sorted[index + 1].id : null,
  };
}
