// What a function says of itself during `driver count`: metrics, states and nodes of a search.

let activeMetrics = null;

/** The states of the current call: a `Map` for each part of a key, by how many parts it has. */
let states = new Map();

/** The nodes that the search is in, the innermost last: whether each led to a result yet. */
let openNodes = [];

/** Starts the next call without any states or open nodes. */
export function startCall() {
  states = new Map();
  openNodes = [];
}

/**
 * Records a deterministic domain metric value (e.g. "message_bytes", "queries", "space")
 * for the current `driver count` run. Ignored outside `count` mode.
 */
export function record(metric, value) {
  if (activeMetrics !== null) {
    activeMetrics[metric] = (activeMetrics[metric] ?? 0) + Number(value);
  }
}

/**
 * Says that the function got to a state of the problem it solves: what a call of a recursion is
 * given, as `state(i, j)`. A module can import it and call it itself.
 *
 * `landaulet measure --backend driver` sets how often that happens (`calls`) against how many
 * different states there are (`states`), and says so where the same is solved again and again. Say
 * it first thing in the call, before a result kept is looked up. Leave out of the key what does not
 * change the result. Each call that is measured starts without any states.
 */
export function state(...key) {
  if (activeMetrics === null) return;
  record("calls", 1);
  let isNew = false;
  let node = states;
  for (const part of [key.length, ...key]) {
    let next = node.get(part);
    if (next === undefined) {
      next = new Map();
      node.set(part, next);
      isNew = true;
    }
    node = next;
  }
  if (isNew) record("states", 1);
}

/**
 * Says that a search got to a node: first thing in the call of the recursion. Every way out of the
 * call has to say `leaveNode()`. Where there is a result, say `useful()`. A module can import the
 * three and call them itself.
 *
 * `landaulet measure --backend driver` sets how many nodes there are (`nodes`) against how many led
 * to a result (`live`), themselves or by a node within: only the others can be pruned.
 */
export function enterNode() {
  if (activeMetrics === null) return;
  openNodes.push(false);
  record("nodes", 1);
  // Told also if none does.
  record("live", 0);
}

/**
 * Says that the search found a result, as a solution or a better one than before, in the innermost
 * node.
 */
export function useful() {
  if (openNodes.length > 0) openNodes[openNodes.length - 1] = true;
}

/** Says that the search leaves the innermost node. */
export function leaveNode() {
  if (openNodes.pop()) {
    record("live", 1);
    useful();
  }
}

/** Runs `action` and returns what was recorded meanwhile. */
export function collect(action) {
  const collected = {};
  const previous = activeMetrics;
  activeMetrics = collected;
  try {
    action();
  } finally {
    activeMetrics = previous;
    startCall();
  }
  return collected;
}
