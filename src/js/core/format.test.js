import test from "node:test";
import assert from "node:assert/strict";
import {
  normalizeDisplayDate,
  displayToIso,
  isoToDisplay,
  goalDateRangeLabel,
  dayBreakdownLabel,
} from "./format.js";

test("normalizeDisplayDate: dd/mm/yyyy", () => {
  assert.deepEqual(normalizeDisplayDate("01/01/2026"), { iso: "2026-01-01", display: "01/01/2026" });
  assert.deepEqual(normalizeDisplayDate("1/1/2026"), { iso: "2026-01-01", display: "01/01/2026" });
});

test("normalizeDisplayDate: ddmmyyyy compact", () => {
  assert.deepEqual(normalizeDisplayDate("01012026"), { iso: "2026-01-01", display: "01/01/2026" });
});

test("normalizeDisplayDate: invalid returns null", () => {
  assert.equal(normalizeDisplayDate(""), null);
  assert.equal(normalizeDisplayDate("31112026"), null); // 31/11 không tồn tại
  assert.equal(normalizeDisplayDate("99/99/2026"), null);
  assert.equal(normalizeDisplayDate("01-01-2026"), null); // không hỗ trợ theo spec
});

test("displayToIso dùng normalization", () => {
  assert.equal(displayToIso("01012026"), "2026-01-01");
  assert.equal(displayToIso("1/1/2026"), "2026-01-01");
  assert.equal(displayToIso("31112026"), null);
});

test("isoToDisplay pad đúng", () => {
  assert.equal(isoToDisplay("2026-1-1"), "01/01/2026");
  assert.equal(isoToDisplay("2026-01-01"), "01/01/2026");
});

test("goalDateRangeLabel", () => {
  assert.equal(goalDateRangeLabel("2026-07-01", "2026-07-11"), "01/07/2026 – 11/07/2026");
  assert.equal(goalDateRangeLabel("", "2026-07-11"), "");
});

test("dayBreakdownLabel", () => {
  assert.equal(
    dayBreakdownLabel({ done: 1, missed: 8, future: 2 }),
    "Hoàn thành 1 · Bỏ lỡ 8 · Còn lại 2",
  );
});

