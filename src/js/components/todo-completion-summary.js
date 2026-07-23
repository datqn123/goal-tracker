import { el } from "../core/dom.js";
import { formatDateVi } from "../core/format.js";

function isoFromDate(date) {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

export function completionHeatmapLevel(completed) {
  return Math.max(0, Math.min(4, Math.trunc(Number(completed) || 0)));
}

export function completionHeatmapTooltip({ date, completed }) {
  return `${formatDateVi(date)}: ${completed} Todo hoàn thành`;
}

export function weekCompletionLabel(completedThisWeek) {
  return `Đã hoàn thành ${completedThisWeek} việc`;
}

/**
 * Builds a 2D array of weeks (each week = 7 cells, Sun–Sat).
 * Cells outside [rangeStart, rangeEnd] have { outside: true }.
 * In-range dates missing from dailyCompletions default to completed: 0.
 */
export function buildCompletionHeatmapWeeks({ rangeStart, rangeEnd, dailyCompletions }) {
  const map = new Map((dailyCompletions ?? []).map((d) => [d.date, d.completed]));

  // Pad grid start back to the nearest Sunday
  const startDate = new Date(`${rangeStart}T12:00:00`);
  const gridStart = new Date(startDate);
  gridStart.setDate(gridStart.getDate() - startDate.getDay()); // getDay() 0=Sun

  // Pad grid end forward to the nearest Saturday
  const endDate = new Date(`${rangeEnd}T12:00:00`);
  const gridEnd = new Date(endDate);
  gridEnd.setDate(gridEnd.getDate() + (6 - endDate.getDay()));

  const weeks = [];
  const cursor = new Date(gridStart);

  while (cursor <= gridEnd) {
    const week = [];
    for (let i = 0; i < 7; i++) {
      const iso = isoFromDate(cursor);
      const inRange = iso >= rangeStart && iso <= rangeEnd;
      week.push(
        inRange
          ? { date: iso, completed: map.get(iso) ?? 0 }
          : { date: iso, outside: true, completed: 0 },
      );
      cursor.setDate(cursor.getDate() + 1);
    }
    weeks.push(week);
  }

  return weeks;
}

export function heatmapCellClassName(completed) {
  const level = completionHeatmapLevel(completed);
  return `heatmap-github__cell heatmap-github__cell--l${level}`;
}

export function renderWeekCompletionSummary(completedThisWeek) {
  return el("div", { className: "todo-board__completion-panel" }, [
    el("p", {
      className: "todo-board__completion-count",
      text: weekCompletionLabel(completedThisWeek),
    }),
  ]);
}

export function renderTodoCompletionHeatmap(report) {
  const { rangeStart, rangeEnd, dailyCompletions } = report;
  const weeks = buildCompletionHeatmapWeeks({ rangeStart, rangeEnd, dailyCompletions });

  const dayLabels = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
  const labelsCol = el("div", { className: "heatmap-github__labels" });
  for (const label of dayLabels) {
    labelsCol.append(el("span", { className: "heatmap-github__day-label", text: label }));
  }

  const grid = el("div", { className: "heatmap-github__grid" });
  for (const week of weeks) {
    const weekCol = el("div", { className: "heatmap-github__week" });
    for (const day of week) {
      if (day.outside) {
        weekCol.append(el("span", { className: "heatmap-github__cell heatmap-github__cell--pad" }));
      } else {
        const tooltip = completionHeatmapTooltip(day);
        weekCol.append(
          el("span", {
            className: heatmapCellClassName(day.completed),
            title: tooltip,
            "aria-label": tooltip,
            role: "img",
          }),
        );
      }
    }
    grid.append(weekCol);
  }

  return el("div", { className: "todo-board__completion-panel" }, [
    el("div", { className: "todo-board__completion-scroll" }, [
      el("div", { className: "heatmap-github" }, [labelsCol, grid]),
    ]),
  ]);
}

export function renderCompletionReportError(onRetry) {
  const btn = el("button", { className: "btn btn--secondary", text: "Thử lại" });
  btn.addEventListener("click", onRetry);
  return el("div", { className: "todo-board__completion-panel todo-completion-summary__error" }, [
    el("span", { text: "Không tải được thống kê hoàn thành" }),
    btn,
  ]);
}
