import test from "node:test";
import assert from "node:assert/strict";
import {
  DURATION_UNIT_OPTIONS,
  PERIOD_OPTIONS,
  TODO_THROUGHPUT_TITLE,
  buildTodoDashboardMetrics,
  formatTodoStreakSubtitle,
  formatDurationMinutes,
  periodData,
  periodTitle,
} from "./todo-dashboard-view.js";

test("dashboard names calendar-week throughput accurately", () => {
  assert.equal(TODO_THROUGHPUT_TITLE, "Hoàn thành tuần này");
});

test("dashboard separates completed from scheduled instead of producing a rate", () => {
  assert.deepEqual(
    buildTodoDashboardMetrics({
      completedToday: 3,
      scheduledToday: 1,
      openTotal: 7,
      inProgressTotal: 2,
    }).map(({ label, value }) => [label, value]),
    [
      ["Hoàn thành hôm nay", 3],
      ["Đã xếp hôm nay", 1],
      ["Việc đang mở", 7],
      ["Đang làm", 2],
    ],
  );
});

test("streak copy describes days with real completion", () => {
  assert.equal(formatTodoStreakSubtitle(5), "Tốt nhất: 5 ngày có hoàn thành");
});

test("dashboard period title and data select the requested calendar range", () => {
  const report = {
    dailyCompletionWeek: [{ date: "2026-07-13", completed: 1 }],
    dailyCompletionMonth: [{ date: "2026-07-01", completed: 3 }],
  };
  assert.equal(periodTitle("week"), "Hoàn thành tuần này");
  assert.equal(periodTitle("month"), "Hoàn thành tháng này");
  assert.deepEqual(periodData(report, "week"), report.dailyCompletionWeek);
  assert.deepEqual(periodData(report, "month"), report.dailyCompletionMonth);
  assert.deepEqual(periodData({}, "month"), []);
});

test("dashboard period and duration controls expose the approved options", () => {
  assert.deepEqual(PERIOD_OPTIONS, [
    { value: "week", label: "Tuần này" },
    { value: "month", label: "Tháng này" },
  ]);
  assert.deepEqual(DURATION_UNIT_OPTIONS, [
    { value: "minutes", label: "Phút" },
    { value: "hours", label: "Giờ" },
    { value: "days", label: "Ngày" },
  ]);
});

test("dashboard formats logged minutes as minutes, hours, or days without dropping remainder", () => {
  assert.equal(formatDurationMinutes(0, "minutes"), "0 phút");
  assert.equal(formatDurationMinutes(0, "hours"), "0 giờ");
  assert.equal(formatDurationMinutes(0, "days"), "0 ngày");
  assert.equal(formatDurationMinutes(30, "minutes"), "30 phút");
  assert.equal(formatDurationMinutes(30, "hours"), "0 giờ 30 phút");
  assert.equal(formatDurationMinutes(30, "days"), "0 ngày 30 phút");
  assert.equal(formatDurationMinutes(59, "hours"), "0 giờ 59 phút");
  assert.equal(formatDurationMinutes(60, "hours"), "1 giờ");
  assert.equal(formatDurationMinutes(60, "days"), "0 ngày 1 giờ");
  assert.equal(formatDurationMinutes(90, "minutes"), "90 phút");
  assert.equal(formatDurationMinutes(90, "hours"), "1 giờ 30 phút");
  assert.equal(formatDurationMinutes(90, "days"), "0 ngày 1 giờ 30 phút");
  assert.equal(formatDurationMinutes(1439, "days"), "0 ngày 23 giờ 59 phút");
  assert.equal(formatDurationMinutes(1440, "hours"), "24 giờ");
  assert.equal(formatDurationMinutes(1440, "days"), "1 ngày");
  assert.equal(formatDurationMinutes(1500, "minutes"), "1500 phút");
  assert.equal(formatDurationMinutes(1500, "hours"), "25 giờ");
  assert.equal(formatDurationMinutes(1500, "days"), "1 ngày 1 giờ");
});
