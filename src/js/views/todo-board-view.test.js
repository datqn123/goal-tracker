import test from "node:test";
import assert from "node:assert/strict";
import {
  buildTodoCreatePayload,
  buildTodoUpdatePayload,
  completionPresentationForScope,
  isTodoReminderAvailable,
  resolveBoardScope,
  resolveTodoReminderDefaults,
  TODO_UNSCHEDULED_REMINDER_HINT,
} from "./todo-board-view.js";
import { DEFAULT_REMINDER_TIME } from "../components/reminder-time.js";

test("resolveBoardScope keeps known scopes and falls back to all", () => {
  assert.equal(resolveBoardScope("today"), "today");
  assert.equal(resolveBoardScope("week"), "week");
  assert.equal(resolveBoardScope("all"), "all");
  assert.equal(resolveBoardScope("nope"), "all");
  assert.equal(resolveBoardScope(null), "all");
});

test("create payload keeps canonical duration and lane status", () => {
  assert.deepEqual(
    buildTodoCreatePayload({
      title: "Học tiếng Nhật",
      priority: "high",
      status: "in_progress",
      estimatedDurationMinutes: 120,
    }),
    {
      title: "Học tiếng Nhật",
      notes: null,
      priority: "high",
      estimatedDurationMinutes: 120,
      status: "in_progress",
    },
  );
});

test("create payload uses null for an optional duration", () => {
  assert.deepEqual(
    buildTodoCreatePayload({ title: "Không đặt thời lượng" }),
    {
      title: "Không đặt thời lượng",
      notes: null,
      priority: "medium",
      estimatedDurationMinutes: null,
    },
  );
});

test("completion presentation is scope driven and independent from search", () => {
  const report = {
    completedThisWeek: 3,
    rangeStart: "2025-07-19",
    rangeEnd: "2026-07-18",
    dailyCompletions: [],
  };
  assert.deepEqual(completionPresentationForScope("today", report), { kind: "none" });
  assert.deepEqual(completionPresentationForScope("week", report), {
    kind: "week",
    completedThisWeek: 3,
  });
  assert.equal(completionPresentationForScope("all", report).kind, "heatmap");
});

test("unscheduled reminder hint matches backend validation message", () => {
  assert.equal(TODO_UNSCHEDULED_REMINDER_HINT, "Todo chưa có ngày xếp lịch không thể bật nhắc");
});

test("reminder controls are unavailable without scheduleDate", () => {
  assert.equal(isTodoReminderAvailable(null), false);
  assert.equal(isTodoReminderAvailable(undefined), false);
  assert.equal(isTodoReminderAvailable(""), false);
  assert.equal(isTodoReminderAvailable("   "), false);
});

test("reminder controls are available with scheduleDate", () => {
  assert.equal(isTodoReminderAvailable("2026-07-18"), true);
});

test("resolveTodoReminderDefaults uses 09:00 enabled for create", () => {
  assert.deepEqual(resolveTodoReminderDefaults(null), {
    enabled: true,
    time: DEFAULT_REMINDER_TIME,
  });
  assert.deepEqual(resolveTodoReminderDefaults(undefined), {
    enabled: true,
    time: DEFAULT_REMINDER_TIME,
  });
});

test("resolveTodoReminderDefaults reads Todo response fields", () => {
  assert.deepEqual(
    resolveTodoReminderDefaults({ reminderEnabled: true, reminderTime: "18:30" }),
    { enabled: true, time: "18:30" },
  );
  assert.deepEqual(
    resolveTodoReminderDefaults({ reminderEnabled: false, reminderTime: null }),
    { enabled: false, time: DEFAULT_REMINDER_TIME },
  );
});

test("update payload omits reminder fields when unscheduled", () => {
  const payload = buildTodoUpdatePayload({
    title: "A",
    notes: "",
    priority: "medium",
    nextSchedule: null,
    initialSchedule: "2026-07-18",
    reminderEnabled: true,
    reminderTime: "10:00",
    initialReminderEnabled: true,
    initialReminderTime: "09:00",
  });
  assert.deepEqual(payload, {
    title: "A",
    notes: "",
    priority: "medium",
    scheduleDate: null,
  });
  assert.equal("reminderEnabled" in payload, false);
  assert.equal("reminderTime" in payload, false);
});

test("update payload omits unchanged reminder when scheduled", () => {
  const payload = buildTodoUpdatePayload({
    title: "A",
    notes: "n",
    priority: "high",
    nextSchedule: "2026-07-18",
    initialSchedule: "2026-07-18",
    reminderEnabled: true,
    reminderTime: "09:00",
    initialReminderEnabled: true,
    initialReminderTime: "09:00",
  });
  assert.deepEqual(payload, {
    title: "A",
    notes: "n",
    priority: "high",
  });
});

test("update payload includes reminderEnabled when toggled", () => {
  const payload = buildTodoUpdatePayload({
    title: "A",
    notes: "",
    priority: "medium",
    nextSchedule: "2026-07-18",
    initialSchedule: "2026-07-18",
    reminderEnabled: false,
    reminderTime: "09:00",
    initialReminderEnabled: true,
    initialReminderTime: "09:00",
  });
  assert.equal(payload.reminderEnabled, false);
  assert.equal("reminderTime" in payload, false);
});

test("update payload includes reminderTime when clock changes", () => {
  const payload = buildTodoUpdatePayload({
    title: "A",
    notes: "",
    priority: "medium",
    nextSchedule: "2026-07-18",
    initialSchedule: "2026-07-18",
    reminderEnabled: true,
    reminderTime: "18:30",
    initialReminderEnabled: true,
    initialReminderTime: "09:00",
  });
  assert.equal(payload.reminderTime, "18:30");
  assert.equal("reminderEnabled" in payload, false);
});

test("update payload can include both toggle and time when scheduled", () => {
  const payload = buildTodoUpdatePayload({
    title: "A",
    notes: "",
    priority: "low",
    nextSchedule: "2026-07-20",
    initialSchedule: null,
    reminderEnabled: true,
    reminderTime: "07:15",
    initialReminderEnabled: false,
    initialReminderTime: "09:00",
  });
  assert.deepEqual(payload, {
    title: "A",
    notes: "",
    priority: "low",
    scheduleDate: "2026-07-20",
    reminderEnabled: true,
    reminderTime: "07:15",
  });
});
