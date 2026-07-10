import { el, clear } from "../core/dom.js";
import { todoBoardPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { onThemeChange } from "../core/theme.js";
import { renderTopbar } from "../components/topbar.js";
import { renderStreakHero } from "../components/streak-display.js";
import { getTodoOverviewReport } from "../services/todos.js";

const STATUS_ROWS = [
  { key: "backlog", label: "Backlog" },
  { key: "todo", label: "Cần làm" },
  { key: "inProgress", label: "Đang làm" },
  { key: "done", label: "Hoàn thành" },
];

const chartByCanvas = new WeakMap();

function chartBarColor() {
  return (
    getComputedStyle(document.documentElement).getPropertyValue("--color-chart-bar").trim() ||
    "rgba(0, 105, 72, 0.7)"
  );
}

/**
 * Throughput bar from dailyCompletionWeek.
 * renderWeeklyBar expects { weekLabel, percent } — not compatible with day counts,
 * so this adapts Chart.js the same way as renderWeeklyMinutesBar.
 */
function renderDailyThroughputBar(canvas, dailyCompletionWeek) {
  const existing = chartByCanvas.get(canvas);
  if (existing) existing.destroy();
  if (!window.Chart) return;

  const days = dailyCompletionWeek ?? [];
  const chart = new window.Chart(canvas, {
    type: "bar",
    data: {
      labels: days.map((d) => d.date?.slice(5) ?? ""),
      datasets: [
        {
          label: "Hoàn thành",
          data: days.map((d) => d.completed ?? 0),
          backgroundColor: chartBarColor(),
          borderRadius: 4,
        },
      ],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      scales: { y: { beginAtZero: true, ticks: { precision: 0 } } },
      plugins: {
        legend: { display: false },
        tooltip: {
          callbacks: {
            afterLabel(ctx) {
              const d = days[ctx.dataIndex];
              if (!d) return "";
              return `Lịch: ${d.scheduled ?? 0}`;
            },
          },
        },
      },
    },
  });
  chartByCanvas.set(canvas, chart);
}

function iconEl(name) {
  return el("i", { "data-lucide": name, "aria-hidden": "true" });
}

function metricCard(label, value, lucide) {
  return el("div", { className: "todo-dash__metric" }, [
    el("div", { className: "todo-dash__metric-icon" }, [iconEl(lucide)]),
    el("div", { className: "todo-dash__metric-body" }, [
      el("div", { className: "mini-stat__label", text: label }),
      el("div", { className: "mini-stat__value", text: String(value) }),
    ]),
  ]);
}

function workflowPanel(statusCounts) {
  const counts = statusCounts ?? {};
  const openTotal =
    (counts.backlog ?? 0) + (counts.todo ?? 0) + (counts.inProgress ?? 0);
  const inProgress = counts.inProgress ?? 0;
  const overload = openTotal > 0 && inProgress >= Math.max(3, Math.ceil(openTotal * 0.5));

  return el("section", { className: "todo-dash__panel" }, [
    el("h3", { className: "todo-dash__panel-title", text: "Phân bố workflow" }),
    el(
      "ul",
      { className: "todo-dash__status-list" },
      STATUS_ROWS.map(({ key, label }) => {
        const n = counts[key] ?? 0;
        const classes = ["todo-dash__status-row"];
        if (key === "inProgress" && overload) classes.push("todo-dash__status-row--overload");
        return el("li", { className: classes.join(" ") }, [
          el("span", { className: "todo-dash__status-label", text: label }),
          el("span", { className: "todo-dash__status-count", text: String(n) }),
        ]);
      }),
    ),
    overload
      ? el("p", {
          className: "todo-dash__hint",
          text: "Đang làm đang chiếm nhiều việc mở — cân nhắc hoàn thành trước khi nhận thêm.",
        })
      : null,
  ]);
}

function priorityPanel(highPriorityOpen) {
  const n = highPriorityOpen ?? 0;
  return el("section", { className: "todo-dash__panel todo-dash__priority" }, [
    el("h3", { className: "todo-dash__panel-title", text: "Ưu tiên cao" }),
    el("p", {
      className: "todo-dash__priority-value",
      text: `${n} việc ưu tiên cao đang mở`,
    }),
    el(
      "button",
      {
        className: "btn btn--ghost todo-dash__priority-action",
        type: "button",
        "aria-label": "Mở Todo Board",
        onClick: () => navigate(todoBoardPath()),
      },
      [iconEl("kanban"), el("span", { text: "Mở board" })],
    ),
  ]);
}

function secondaryPanel(report) {
  return el("section", { className: "todo-dash__secondary" }, [
    renderStreakHero(report.streak?.current ?? 0, {
      title: "STREAK TODO",
      subtitle: `Best: ${report.streak?.longest ?? 0} ngày (all-done)`,
    }),
    el("div", { className: "todo-dash__time-row" }, [
      el("div", { className: "todo-dash__time-item" }, [
        el("span", { className: "mini-stat__label", text: "Phút tuần" }),
        el("span", { className: "mini-stat__value", text: String(report.minutesThisWeek ?? 0) }),
      ]),
      el("div", { className: "todo-dash__time-item" }, [
        el("span", { className: "mini-stat__label", text: "Phút tháng" }),
        el("span", { className: "mini-stat__value", text: String(report.minutesThisMonth ?? 0) }),
      ]),
    ]),
  ]);
}

export async function mountTodoDashboardView(container, headerEl, isCurrent) {
  let removeThemeListener = null;
  let weekData = null;

  clear(headerEl);
  headerEl.append(
    renderTopbar({
      title: "Todo — Dashboard",
      subtitle: "Công việc hiện tại, throughput và sức khỏe workflow",
    }),
  );

  clear(container);
  const view = el("div", { className: "view todo-dash" });
  container.append(view);

  const backBtn = el(
    "button",
    {
      className: "btn btn--ghost todo-dash__back",
      type: "button",
      "aria-label": "Quay lại Board",
      onClick: () => navigate(todoBoardPath()),
    },
    [iconEl("arrow-left"), el("span", { text: "Board" })],
  );
  view.append(el("div", { className: "view-header" }, [backBtn]));

  let report;
  try {
    report = await getTodoOverviewReport();
  } catch (err) {
    if (isCurrent()) {
      view.append(
        el("div", { className: "form-error", text: err.message ?? "Không tải được dashboard" }),
      );
    }
    queueMicrotask(() => window.lucide?.createIcons?.());
    return;
  }
  if (!isCurrent()) return;

  const completedToday = report.completedToday ?? 0;
  const scheduledToday = report.scheduledToday ?? 0;
  const completionRate =
    scheduledToday > 0 ? Math.round((completedToday / scheduledToday) * 100) : 0;

  view.append(
    el("div", { className: "todo-dash__metrics" }, [
      metricCard("Hoàn thành hôm nay", `${completedToday}/${scheduledToday}`, "check-circle-2"),
      metricCard("Việc đang mở", report.openTotal ?? 0, "circle-dashed"),
      metricCard("Đang làm", report.inProgressTotal ?? 0, "loader"),
      metricCard("Tỷ lệ hoàn thành", `${completionRate}%`, "percent"),
    ]),
  );

  weekData = report.dailyCompletionWeek ?? [];
  const chartPanel = el("section", { className: "todo-dash__panel todo-dash__chart-panel" }, [
    el("h3", { className: "todo-dash__panel-title", text: "Throughput 7 ngày" }),
    el("div", { className: "todo-dash__chart-wrap chart-wrap" }, [el("canvas")]),
  ]);

  const grid = el("div", { className: "todo-dash__grid" }, [
    chartPanel,
    workflowPanel(report.statusCounts),
    priorityPanel(report.highPriorityOpen),
    secondaryPanel(report),
  ]);
  view.append(grid);

  const canvas = chartPanel.querySelector("canvas");
  renderDailyThroughputBar(canvas, weekData);

  if (removeThemeListener) removeThemeListener();
  removeThemeListener = onThemeChange(() => {
    if (!isCurrent() || !weekData) return;
    const chartCanvas = view.querySelector(".todo-dash__chart-wrap canvas");
    if (chartCanvas) renderDailyThroughputBar(chartCanvas, weekData);
  });

  queueMicrotask(() => window.lucide?.createIcons?.());
}
