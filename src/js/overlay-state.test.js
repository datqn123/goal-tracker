import test from "node:test";
import assert from "node:assert/strict";
import {
  COLLAPSED_SIZE,
  ENCOURAGEMENTS,
  EXPANDED_SIZE,
  selectEncouragement,
} from "./overlay-state.js";

test("overlay card uses fixed expanded and collapsed sizes", () => {
  assert.deepEqual(EXPANDED_SIZE, { width: 360, height: 480 });
  assert.deepEqual(COLLAPSED_SIZE, { width: 48, height: 48 });
});

test("encouragement changes only when entering the empty state", () => {
  const first = selectEncouragement(null, false, true, () => 0);
  assert.equal(first, ENCOURAGEMENTS[0]);
  assert.equal(selectEncouragement(first, true, true, () => 0.5), first);
  assert.equal(selectEncouragement(first, true, false, () => 0.5), null);
});
