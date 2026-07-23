import test from "node:test";
import assert from "node:assert/strict";
import {
  DISMISS_LABEL,
  SNOOZE_LABEL,
  applyReminderUpdated,
  buildAlarmCardModel,
  formatSnoozeCountdown,
  isTerminalState,
  ownerKindLabel,
  upsertOccurrence,
} from "./reminder-alarm.js";

const basePayload = {
  occurrenceId: 1,
  ownerKind: "todo",
  ownerId: 42,
  reminderDate: "2026-07-18",
  nextFireAt: "2026-07-18T09:00:00+07:00",
  state: "active",
  snoozedUntil: null,
  itemTitle: "Viết báo cáo",
};

test("action labels are exactly Tắt and Nhắc lại sau 5 phút", () => {
  const model = buildAlarmCardModel(basePayload);
  assert.deepEqual(model.actions, [DISMISS_LABEL, SNOOZE_LABEL]);
  assert.equal(DISMISS_LABEL, "Tắt");
  assert.equal(SNOOZE_LABEL, "Nhắc lại sau 5 phút");
});

test("card model exposes type, title, and due date", () => {
  const model = buildAlarmCardModel(basePayload);
  assert.equal(model.typeLabel, "Todo");
  assert.equal(model.title, "Viết báo cáo");
  assert.equal(model.dueDateLabel, "18/07/2026");
  assert.equal(ownerKindLabel("goal"), "Mục tiêu");
});

test("empty occurrence list stays empty after terminal update", () => {
  const empty = applyReminderUpdated([], {
    ...basePayload,
    state: "dismissed",
  });
  assert.deepEqual(empty, []);
  assert.equal(isTerminalState("dismissed"), true);
  assert.equal(isTerminalState("suppressed"), true);
  assert.equal(isTerminalState("active"), false);
});

test("dismissed and suppressed updates remove the card", () => {
  const withActive = upsertOccurrence([], basePayload);
  assert.equal(withActive.length, 1);

  const afterDismiss = applyReminderUpdated(withActive, {
    ...basePayload,
    state: "dismissed",
  });
  assert.deepEqual(afterDismiss, []);

  const again = upsertOccurrence([], basePayload);
  const afterSuppress = applyReminderUpdated(again, {
    ...basePayload,
    state: "suppressed",
  });
  assert.deepEqual(afterSuppress, []);
});

test("5-minute countdown label formats remaining time", () => {
  const now = new Date("2026-07-18T09:00:00+07:00");
  const inFive = new Date(now.getTime() + 5 * 60 * 1000).toISOString();
  assert.equal(formatSnoozeCountdown(inFive, now), "Nhắc lại sau 5:00");

  const model = buildAlarmCardModel(
    {
      ...basePayload,
      state: "snoozed",
      snoozedUntil: inFive,
      nextFireAt: inFive,
    },
    now,
  );
  assert.equal(model.countdownLabel, "Nhắc lại sau 5:00");
});

test("snooze update refreshes countdown without removing the card", () => {
  const now = new Date("2026-07-18T09:00:00+07:00");
  const until = new Date(now.getTime() + 5 * 60 * 1000).toISOString();
  const list = upsertOccurrence([], basePayload);
  const snoozed = applyReminderUpdated(list, {
    ...basePayload,
    state: "snoozed",
    snoozedUntil: until,
    nextFireAt: until,
  });
  assert.equal(snoozed.length, 1);
  assert.equal(snoozed[0].state, "snoozed");
  assert.equal(buildAlarmCardModel(snoozed[0], now).countdownLabel, "Nhắc lại sau 5:00");
});
