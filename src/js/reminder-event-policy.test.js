import test from "node:test";
import assert from "node:assert/strict";
import {
  REMINDER_ALARM_OWNED_EVENTS,
  formatReminderActionError,
  isReminderAlarmOwnedEvent,
  shouldRemountMainOnReminderEvent,
} from "./reminder-event-policy.js";

test("reminder events are owned by the alarm window", () => {
  assert.deepEqual([...REMINDER_ALARM_OWNED_EVENTS], [
    "reminder-fired",
    "reminder-updated",
  ]);
  assert.equal(isReminderAlarmOwnedEvent("reminder-fired"), true);
  assert.equal(isReminderAlarmOwnedEvent("reminder-updated"), true);
  assert.equal(isReminderAlarmOwnedEvent("todos-changed"), false);
});

test("main window never remounts for reminder events", () => {
  assert.equal(shouldRemountMainOnReminderEvent("reminder-fired"), false);
  assert.equal(shouldRemountMainOnReminderEvent("reminder-updated"), false);
  assert.equal(shouldRemountMainOnReminderEvent("todos-changed"), false);
});

test("formatReminderActionError prefers message and keeps a Vietnamese fallback", () => {
  assert.equal(formatReminderActionError(new Error("Lỗi mạng")), "Lỗi mạng");
  assert.equal(formatReminderActionError("  Timeout  "), "Timeout");
  assert.equal(
    formatReminderActionError(null),
    "Không thực hiện được thao tác nhắc",
  );
  assert.equal(
    formatReminderActionError({}),
    "Không thực hiện được thao tác nhắc",
  );
});
