import test from "node:test";
import assert from "node:assert/strict";
import { durationToMinutes, MAX_DURATION_MINUTES } from "./duration-input.js";

test("durationToMinutes converts minutes and hours", () => {
  assert.deepEqual(durationToMinutes("90", "minutes"), { minutes: 90, error: null });
  assert.deepEqual(durationToMinutes("2", "hours"), { minutes: 120, error: null });
});

test("durationToMinutes treats blank input as optional", () => {
  assert.deepEqual(durationToMinutes("   ", "minutes"), { minutes: null, error: null });
  assert.deepEqual(durationToMinutes(null, "hours"), { minutes: null, error: null });
});

test("durationToMinutes rejects invalid, non-positive and unsafe values", () => {
  for (const value of ["0", "-1", "1.5", "Infinity", "abc"]) {
    assert.notEqual(durationToMinutes(value, "minutes").error, null);
  }
  assert.notEqual(durationToMinutes("9007199254740991", "hours").error, null);
  assert.notEqual(durationToMinutes("1", "days").error, null);
  assert.equal(durationToMinutes(String(MAX_DURATION_MINUTES), "minutes").error, null);
  assert.notEqual(durationToMinutes(String(MAX_DURATION_MINUTES + 1), "minutes").error, null);
});
