import test from "node:test";
import assert from "node:assert/strict";
import {
  COLLAPSED_DRAG_THRESHOLD_PX,
  isDragThresholdExceeded,
} from "./overlay-drag.js";

test("collapsed icon requires six pixels before dragging", () => {
  const start = { clientX: 100, clientY: 100 };
  assert.equal(COLLAPSED_DRAG_THRESHOLD_PX, 6);
  assert.equal(isDragThresholdExceeded(start, { clientX: 105, clientY: 100 }), false);
  assert.equal(isDragThresholdExceeded(start, { clientX: 106, clientY: 100 }), true);
});

test("collapsed icon recognizes diagonal drag distance", () => {
  const start = { clientX: 0, clientY: 0 };
  assert.equal(isDragThresholdExceeded(start, { clientX: 4, clientY: 4 }), false);
  assert.equal(isDragThresholdExceeded(start, { clientX: 5, clientY: 5 }), true);
  assert.equal(isDragThresholdExceeded(start, { clientX: 0, clientY: 0 }), false);
});
