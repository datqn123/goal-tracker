import test from "node:test";
import assert from "node:assert/strict";
import {
  countdownRemainingSeconds,
  overlayTimerSeconds,
  resumeDisplayBaseSec,
  collapsedOverlayClockText,
} from "./overlay-timer.js";

test("paused overlay shows logged today seconds instead of zero", () => {
  assert.equal(overlayTimerSeconds({ running: false, liveSeconds: 12, todaySeconds: 90 }), 90);
  assert.equal(overlayTimerSeconds({ running: false, liveSeconds: 12, todaySeconds: 0 }), 0);
  assert.equal(overlayTimerSeconds({ running: false, liveSeconds: 12, todaySeconds: null }), 0);
});

test("running overlay prefers live seconds", () => {
  assert.equal(overlayTimerSeconds({ running: true, liveSeconds: 12, todaySeconds: 90 }), 12);
});

test("duration todos show remaining time from actual seconds", () => {
  assert.equal(
    overlayTimerSeconds({
      running: true,
      liveSeconds: 30,
      todaySeconds: 0,
      estimatedDurationMinutes: 2,
    }),
    90,
  );
  assert.equal(
    overlayTimerSeconds({
      running: false,
      liveSeconds: 0,
      todaySeconds: 130,
      estimatedDurationMinutes: 2,
    }),
    0,
  );
  assert.equal(countdownRemainingSeconds(2, 999), 0);
  assert.equal(countdownRemainingSeconds(null, 999), null);
});

test("resume continues from logged today seconds", () => {
  assert.equal(resumeDisplayBaseSec(90), 90);
  assert.equal(resumeDisplayBaseSec(0), 0);
  assert.equal(resumeDisplayBaseSec(undefined), 0);
});

test("collapsed clock shows HH:MM:SS when running", () => {
  assert.equal(
    collapsedOverlayClockText({ running: true, liveSeconds: 3661 }),
    "01:01:01",
  );
});

test("collapsed clock uses countdown when duration is set", () => {
  assert.equal(
    collapsedOverlayClockText({ running: true, liveSeconds: 30, estimatedDurationMinutes: 2 }),
    "00:01:30",
  );
});

test("collapsed clock is null when not running", () => {
  assert.equal(
    collapsedOverlayClockText({ running: false, liveSeconds: 3661 }),
    null,
  );
});
