import { el } from "../core/dom.js";
import { formatDateVi } from "../core/format.js";

const chartByCanvas = new WeakMap();

function chartBarColor() {
  return getComputedStyle(document.documentElement).getPropertyValue("--color-chart-bar").trim()
    || "rgba(0, 105, 72, 0.7)";
}

export function renderWeeklyBar(canvas, weeklyCompletion) {
  const existing = chartByCanvas.get(canvas);
  if (existing) existing.destroy();

  if (!window.Chart) return;

  const chart = new window.Chart(canvas, {
    type: "bar",
    data: {
      labels: weeklyCompletion.map((w) => w.weekLabel),
      datasets: [{
        label: "% hoàn thành",
        data: weeklyCompletion.map((w) => w.percent),
        backgroundColor: chartBarColor(),
        borderRadius: 4,
      }],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      scales: {
        y: { beginAtZero: true, max: 100, ticks: { callback: (v) => `${v}%` } },
      },
      plugins: { legend: { display: false } },
    },
  });

  chartByCanvas.set(canvas, chart);
}

export function renderWeeklyMinutesBar(canvas, dailyMinutesWeek) {
  const existing = chartByCanvas.get(canvas);
  if (existing) existing.destroy();

  if (!window.Chart) return;

  const labels = (dailyMinutesWeek ?? []).map((d) => d.date.slice(8));
  const data = (dailyMinutesWeek ?? []).map((d) => d.minutes ?? 0);

  const chart = new window.Chart(canvas, {
    type: "bar",
    data: {
      labels,
      datasets: [{
        label: "Phút đọc",
        data,
        backgroundColor: chartBarColor(),
        borderRadius: 4,
      }],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      scales: { y: { beginAtZero: true } },
      plugins: { legend: { display: false } },
    },
  });

  chartByCanvas.set(canvas, chart);
}

function toIsoDate(d) {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function heatmapLevel(cell) {
  if (!cell?.inYear) return 0;
  const { doneCount = 0, activeCount = 0, status } = cell.data ?? {};
  if (activeCount > 0 && doneCount > 0) {
    const ratio = doneCount / activeCount;
    if (ratio >= 1) return 4;
    if (ratio >= 0.75) return 3;
    if (ratio >= 0.5) return 2;
    return 1;
  }
  if (status === "skipped") return 0;
  return 0;
}

function heatmapTooltip(cell) {
  if (!cell?.inYear || !cell.iso) return "";
  const { doneCount = 0, activeCount = 0, status } = cell.data ?? {};
  const date = formatDateVi(cell.iso);
  if (activeCount === 0) return `${date} — Ngoài phạm vi`;
  if (doneCount > 0) return `${date} — ${doneCount}/${activeCount} mục tiêu hoàn thành`;
  if (status === "skipped") return `${date} — Đã bỏ qua`;
  return `${date} — Chưa hoàn thành`;
}

export function renderYearHeatmap(container, dayCells) {
  container.replaceChildren();
  if (!dayCells?.length) return;

  const cellMap = new Map(dayCells.map((c) => [c.date, c]));
  const year = parseInt(dayCells[0].date.slice(0, 4), 10);
  const yearStart = new Date(year, 0, 1);
  const endDate = new Date(`${dayCells[dayCells.length - 1].date}T12:00:00`);

  let gridStart = new Date(yearStart);
  const jan1Dow = (gridStart.getDay() + 6) % 7;
  gridStart.setDate(gridStart.getDate() - jan1Dow);

  const endMonday = new Date(endDate);
  const endDow = (endMonday.getDay() + 6) % 7;
  endMonday.setDate(endMonday.getDate() - endDow);

  const weeks = [];
  let cursor = new Date(gridStart);
  while (cursor <= endMonday) {
    const week = [];
    for (let i = 0; i < 7; i++) {
      const iso = toIsoDate(cursor);
      const inYear = cursor >= yearStart && cursor <= endDate;
      const data = cellMap.get(iso);
      week.push({ iso, inYear, data });
      cursor.setDate(cursor.getDate() + 1);
    }
    weeks.push(week);
  }

  const dayLabels = ["T2", "", "T4", "", "T6", "", "CN"];
  const labelsCol = el("div", { className: "heatmap-github__labels" });
  for (const label of dayLabels) {
    labelsCol.append(el("span", { className: "heatmap-github__day-label", text: label }));
  }

  const grid = el("div", { className: "heatmap-github__grid" });
  for (const week of weeks) {
    const weekCol = el("div", { className: "heatmap-github__week" });
    for (const cell of week) {
      const level = heatmapLevel(cell);
      const classes = ["heatmap-github__cell"];
      if (!cell.inYear) classes.push("heatmap-github__cell--pad");
      else if (level > 0) classes.push(`heatmap-github__cell--l${level}`);
      else if (cell.data?.status === "skipped") classes.push("heatmap-github__cell--skipped");
      weekCol.append(el("div", {
        className: classes.join(" "),
        title: heatmapTooltip(cell),
      }));
    }
    grid.append(weekCol);
  }

  const legend = el("div", { className: "heatmap-github__legend" }, [
    el("span", { text: "Ít" }),
    ...[0, 1, 2, 3, 4].map((l) =>
      el("div", { className: `heatmap-github__cell${l === 0 ? "" : ` heatmap-github__cell--l${l}`}` }),
    ),
    el("span", { text: "Nhiều" }),
  ]);

  container.append(
    el("div", { className: "heatmap-github" }, [labelsCol, grid]),
    legend,
  );
}

export function renderHeatmap(container, monthHeatmap) {
  container.replaceChildren();

  const grid = el("div", { className: "heatmap" });

  for (const cell of monthHeatmap) {
    const classes = ["heatmap__cell"];
    if (cell.status === "done") classes.push("heatmap__cell--done");
    else if (cell.status === "skipped") classes.push("heatmap__cell--skipped");
    else if (cell.status == null) classes.push("heatmap__cell--out");
    grid.append(el("div", { className: classes.join(" "), title: cell.date }));
  }

  const labels = el("div", { className: "heatmap__labels" }, [
    el("span", { text: monthHeatmap[0]?.date?.slice(8) ?? "1" }),
    el("span", { text: monthHeatmap[monthHeatmap.length - 1]?.date?.slice(8) ?? "" }),
  ]);
  container.append(grid, labels);
}
