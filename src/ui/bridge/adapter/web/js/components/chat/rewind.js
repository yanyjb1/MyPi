// Rewinding: drop the picked block and everything after it; if the server forks a branch, restore the old cache and switch to the new branch.

import { refresh, rewind as tell } from "../../core/api.js";
import { announce, failed, state } from "../../core/store.js";
import { enter } from "./list.js";

// A cut already on its way to the server: a second click is the first click's question.
let flying = false;

export function cut(turn, block) {
  const held = state.session;
  if (!held || flying) return;
  if (!Number.isSafeInteger(turn) || !Number.isSafeInteger(block)) return;
  const was = snapshot(held);
  if (!trim(held, turn, block)) return;
  held.rewound = "rewound before turn " + turn + " · block " + block;
  state.pinned = true;
  announce("sheet");

  flying = true;
  tell(held.id, turn, block)
    .then((reply) => {
      if (reply && reply.session != null && reply.session !== held.id) {
        restore(held, was);
        held.rewound = null;
        return enter(reply.session).then(() => refresh());
      }
    })
    .catch((e) => {
      restore(held, was);
      held.rewound = null;
      failed(e);
    })
    .finally(() => {
      flying = false;
    });
}

function snapshot(held) {
  return {
    structure: held.structure.map((round) => ({
      ...round,
      ranges: (round.ranges || []).map((range) => [...range]),
    })),
    blocks: new Map(held.blocks),
    view: new Map(held.view),
    live: held.live,
    liveNode: held.liveNode,
    liveTurn: held.liveTurn,
    busy: held.busy,
  };
}

function restore(held, was) {
  held.structure = was.structure;
  held.blocks = was.blocks;
  held.view = was.view;
  held.live = was.live;
  held.liveNode = was.liveNode;
  held.liveTurn = was.liveTurn;
  held.busy = was.busy;
  held.heads = null;
  announce("sheet");
}

// Drop the picked block itself and everything after it, keeping only cached blocks still referenced by the remaining ranges.
function trim(held, turn, block) {
  const at = held.structure.findIndex((round) => round.turn === turn);
  if (at < 0) return false;
  const kept = beforeBlock(held.structure[at].ranges || [], block);
  if (kept.length) {
    const round = held.structure[at];
    held.structure.splice(at + 1);
    held.structure[at] = { ...round, ranges: kept };
  } else {
    held.structure.splice(at);
  }

  const alive = new Set();
  for (const round of held.structure) {
    for (const [lo, hi] of round.ranges || []) {
      for (let id = lo; id <= hi; id += 1) alive.add(id);
    }
  }
  for (const id of [...held.blocks.keys()]) {
    if (!alive.has(id)) held.blocks.delete(id);
  }
  held.view.clear();
  held.heads = null;
  held.live = [];
  held.liveNode = null;
  held.liveTurn = null;
  held.busy = false;
  held.refusalNode = null;
  return true;
}

// Keep only block ids strictly less than `block`.
function beforeBlock(ranges, block) {
  const out = [];
  for (const [lo, hi] of ranges) {
    if (lo >= block) break;
    out.push([lo, Math.min(hi, block - 1)]);
  }
  return out;
}
