import test from "node:test";
import assert from "node:assert/strict";
import { overlayTimerSeconds, resumeDisplayBaseSec } from "./overlay-timer.js";

test("paused overlay shows logged today seconds instead of zero", () => {
  assert.equal(overlayTimerSeconds({ running: false, liveSeconds: 12, todaySeconds: 90 }), 90);
  assert.equal(overlayTimerSeconds({ running: false, liveSeconds: 12, todaySeconds: 0 }), 0);
  assert.equal(overlayTimerSeconds({ running: false, liveSeconds: 12, todaySeconds: null }), 0);
});

test("running overlay prefers live seconds", () => {
  assert.equal(overlayTimerSeconds({ running: true, liveSeconds: 12, todaySeconds: 90 }), 12);
});

test("resume continues from logged today seconds", () => {
  assert.equal(resumeDisplayBaseSec(90), 90);
  assert.equal(resumeDisplayBaseSec(0), 0);
  assert.equal(resumeDisplayBaseSec(undefined), 0);
});
