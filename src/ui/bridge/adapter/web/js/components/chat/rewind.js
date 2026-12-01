// Rewinding: the conversation is cut back to one block. The page cuts itself first, so the reader sees the rows below
// gone at once; the server is told after, and a refusal puts back exactly what was taken.

import { rewind as tell } from "../../core/api.js";
import { announce, failed, state } from "../../core/store.js";

// A cut already on its way to the server: a second click is the first click's question.
let flying = false;

export function cut(turn, block) {
  const held = state.session;
  if (!held || flying) return;
  if (!Number.isSafeInteger(turn) || !Number.isSafeInteger(block)) return;
  const was = snapshot(held);
  if (!trim(held, turn, block)) return;
  held.rewound = "rewound to turn " + turn + " · block " + block;
  state.pinned = true;
  announce("sheet");

  flying = true;
  tell(held.id, turn, block)
    .catch((e) => {
      restore(held, was);
      held.rewound = null;
      failed(e);
    })
    .finally(() => {
      flying = false;
    });
}

// Everything the cut takes, kept as it stood: the round list with every range, the blocks in hand, the nodes laid, and
// the running round the cut stopped.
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
  held.span = null;
  announce("sheet");
}

// The cut itself: this round keeps its ranges up to the block, and every round after it goes. Everything the reader
// held past the block goes with them.
function trim(held, turn, block) {
  const at = held.structure.findIndex((round) => round.turn === turn);
  if (at < 0) return false;
  const kept = keepTo(held.structure[at].ranges || [], block);
  if (!kept.length) return false;
  const round = held.structure[at];
  held.structure.splice(at + 1);
  held.structure[at] = { ...round, ranges: kept };

  for (const id of [...held.blocks.keys()]) {
    if (id > block) held.blocks.delete(id);
  }
  held.view.clear();
  held.heads = null;
  held.span = null;
  held.live = [];
  held.liveNode = null;
  held.liveTurn = null;
  held.busy = false;
  held.refusalNode = null;
  return true;
}

// One round's ranges, cut at the block the reader kept: the range holding it ends there, and the ranges after it go.
function keepTo(ranges, block) {
  const out = [];
  for (const [lo, hi] of ranges) {
    if (hi <= block) {
      out.push([lo, hi]);
      continue;
    }
    if (lo <= block) out.push([lo, block]);
    break;
  }
  return out;
}
