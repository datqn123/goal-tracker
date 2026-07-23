import test from "node:test";
import assert from "node:assert/strict";
import {
  buildCompletionHeatmapWeeks,
  completionHeatmapLevel,
  completionHeatmapTooltip,
  heatmapCellClassName,
  weekCompletionLabel,
} from "./todo-completion-summary.js";

test("maps 0 1 2 3 and 4+ to five levels", () => {
  assert.deepEqual([0, 1, 2, 3, 4, 9].map(completionHeatmapLevel), [0, 1, 2, 3, 4, 4]);
});

test("heatmap cell classes expose an explicit visible zero level", () => {
  assert.equal(heatmapCellClassName(0), "heatmap-github__cell heatmap-github__cell--l0");
  assert.equal(heatmapCellClassName(1), "heatmap-github__cell heatmap-github__cell--l1");
  assert.equal(heatmapCellClassName(2), "heatmap-github__cell heatmap-github__cell--l2");
  assert.equal(heatmapCellClassName(3), "heatmap-github__cell heatmap-github__cell--l3");
  assert.equal(heatmapCellClassName(4), "heatmap-github__cell heatmap-github__cell--l4");
  assert.equal(heatmapCellClassName(9), "heatmap-github__cell heatmap-github__cell--l4");
  assert.equal(heatmapCellClassName(9).includes("--level-"), false);
});

test("tooltip keeps the real count", () => {
  assert.equal(
    completionHeatmapTooltip({ date: "2026-07-18", completed: 9 }),
    "18/07/2026: 9 Todo hoàn thành",
  );
});

test("builds padded weeks without counting padding as activity", () => {
  const weeks = buildCompletionHeatmapWeeks({
    rangeStart: "2025-07-19",
    rangeEnd: "2026-07-18",
    dailyCompletions: [
      { date: "2025-07-19", completed: 1 },
      { date: "2026-07-18", completed: 4 },
    ],
  });
  assert.equal(weeks[0].some((cell) => cell.outside), true);
  assert.equal(weeks.flat().find((cell) => cell.date === "2025-07-19").completed, 1);
  assert.equal(weeks.flat().find((cell) => cell.date === "2026-07-18").completed, 4);
});

test("week label preserves zero", () => {
  assert.equal(weekCompletionLabel(0), "Đã hoàn thành 0 việc");
});

test("every week has exactly 7 cells", () => {
  const weeks = buildCompletionHeatmapWeeks({
    rangeStart: "2026-01-01",
    rangeEnd: "2026-07-18",
    dailyCompletions: [],
  });
  assert.ok(weeks.length > 0);
  for (const week of weeks) {
    assert.equal(week.length, 7, `week length should be 7, got ${week.length}`);
  }
});

test("level 4 for count >= 4 still shows real tooltip count", () => {
  assert.equal(completionHeatmapLevel(4), 4);
  assert.equal(completionHeatmapLevel(9), 4);
  assert.equal(
    completionHeatmapTooltip({ date: "2026-07-18", completed: 9 }),
    "18/07/2026: 9 Todo hoàn thành",
  );
  assert.equal(
    completionHeatmapTooltip({ date: "2026-07-18", completed: 4 }),
    "18/07/2026: 4 Todo hoàn thành",
  );
});
