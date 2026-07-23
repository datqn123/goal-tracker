import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_REMINDER_TIME,
  isValidReminderTime,
  normalizeReminderTime,
} from "./reminder-time.js";

test("DEFAULT_REMINDER_TIME is 09:00", () => {
  assert.equal(DEFAULT_REMINDER_TIME, "09:00");
});

test("isValidReminderTime accepts zero-padded HH:MM in range", () => {
  for (const ok of ["00:00", "09:00", "12:30", "23:59"]) {
    assert.equal(isValidReminderTime(ok), true, ok);
  }
});

test("isValidReminderTime rejects invalid HH:MM", () => {
  for (const bad of [
    "",
    "9:00",
    "09:0",
    "09:00:00",
    "24:00",
    "12:60",
    "ab:cd",
    "9:0",
    " 09:00",
    "09:00 ",
    null,
    undefined,
    900,
  ]) {
    assert.equal(isValidReminderTime(bad), false, String(bad));
  }
});

test("normalizeReminderTime defaults empty values", () => {
  assert.equal(normalizeReminderTime(null), DEFAULT_REMINDER_TIME);
  assert.equal(normalizeReminderTime(undefined), DEFAULT_REMINDER_TIME);
  assert.equal(normalizeReminderTime(""), DEFAULT_REMINDER_TIME);
  assert.equal(normalizeReminderTime("   "), DEFAULT_REMINDER_TIME);
});

test("normalizeReminderTime pads hours and strips seconds", () => {
  assert.equal(normalizeReminderTime("9:00"), "09:00");
  assert.equal(normalizeReminderTime("09:00:00"), "09:00");
  assert.equal(normalizeReminderTime("18:30"), "18:30");
  assert.equal(normalizeReminderTime("7:05:00"), "07:05");
});

test("normalizeReminderTime leaves malformed values for validation", () => {
  assert.equal(normalizeReminderTime("ab:cd"), "ab:cd");
  assert.equal(normalizeReminderTime("24:00"), "24:00");
  assert.equal(normalizeReminderTime("12:60"), "12:60");
});
