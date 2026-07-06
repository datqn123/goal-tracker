import { el } from "../core/dom.js";

const chartByCanvas = new WeakMap();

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
        backgroundColor: "rgba(0, 105, 72, 0.7)",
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

export function renderHeatmap(container, monthHeatmap) {
  container.replaceChildren();
  const isYear = monthHeatmap.length > 60;
  const grid = el("div", { className: `heatmap${isYear ? " heatmap--year" : ""}` });

  for (const cell of monthHeatmap) {
    const classes = ["heatmap__cell"];
    if (cell.status === "done") classes.push("heatmap__cell--done");
    else if (cell.status === "skipped") classes.push("heatmap__cell--skipped");
    else if (cell.status == null) classes.push("heatmap__cell--out");
    grid.append(el("div", { className: classes.join(" "), title: cell.date }));
  }

  if (!isYear) {
    const labels = el("div", { className: "heatmap__labels" }, [
      el("span", { text: monthHeatmap[0]?.date?.slice(8) ?? "1" }),
      el("span", { text: monthHeatmap[monthHeatmap.length - 1]?.date?.slice(8) ?? "" }),
    ]);
    container.append(grid, labels);
  } else {
    container.append(grid);
  }
}

export function renderStreakCard(current, longest) {
  return el("div", { className: "card" }, [
    el("div", { className: "card__title", text: "Streak" }),
    el("div", { className: "metric-value", text: String(current) }),
    el("div", { className: "metric-sub", text: `Dài nhất: ${longest} ngày` }),
  ]);
}
