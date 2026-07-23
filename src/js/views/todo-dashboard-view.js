import { el, clear } from "../core/dom.js";
import { todoBoardPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { onThemeChange } from "../core/theme.js";
import { renderTopbar } from "../components/topbar.js";
import { renderStreakHero } from "../components/streak-display.js";
import { getTodoOverviewReport } from "../services/todos.js";

const STATUS_ROWS = [
  { key: "todo", label: "Cần làm" },
  { key: "inProgress", label: "Đang làm" },
  { key: "done", label: "Hoàn thành" },
];

export const PERIOD_OPTIONS = [
  { value: "week", label: "Tuần này" },
  { value: "month", label: "Tháng này" },
];

export const DURATION_UNIT_OPTIONS = [
  { value: "minutes", label: "Phút" },
  { value: "hours", label: "Giờ" },
  { value: "days", label: "Ngày" },
];

export function periodTitle(period) {
  return period === "month" ? "Hoàn thành tháng này" : "Hoàn thành tuần này";
}

export function periodData(report, period) {
  if (period === "month") return report?.dailyCompletionMonth ?? [];
  return report?.dailyCompletionWeek ?? [];
}

export function formatDurationMinutes(minutes, unit) {
  const totalMinutes = Math.max(0, Math.trunc(Number(minutes) || 0));
  if (unit === "minutes") return `${totalMinutes} phút`;

  const totalHours = Math.floor(totalMinutes / 60);
  const remainingMinutes = totalMinutes % 60;
  if (unit === "hours") {
    // Always keep the hours lead so Phút → Giờ is visible even under 60 minutes.
    if (totalHours === 0 && remainingMinutes === 0) return "0 giờ";
    if (totalHours === 0) return `0 giờ ${remainingMinutes} phút`;
    return remainingMinutes ? `${totalHours} giờ ${remainingMinutes} phút` : `${totalHours} giờ`;
  }

  const days = Math.floor(totalHours / 24);
  const hours = totalHours % 24;
  // Always keep the days lead so Giờ → Ngày is visible under 24 hours.
  const parts = [`${days} ngày`];
  if (hours) parts.push(`${hours} giờ`);
  if (remainingMinutes) parts.push(`${remainingMinutes} phút`);
  return parts.join(" ");
}

export const TODO_THROUGHPUT_TITLE = periodTitle("week");

const chartByCanvas = new WeakMap();

function chartBarColor() {
  return (
    getComputedStyle(document.documentElement).getPropertyValue("--color-chart-bar").trim() ||
    "rgba(0, 105, 72, 0.7)"
  );
}

/**
 * Throughput bar from the selected daily completion series.
 * renderWeeklyBar expects { weekLabel, percent } — not compatible with day counts,
 * so this adapts Chart.js the same way as renderWeeklyMinutesBar.
 */
function renderDailyThroughputBar(canvas, dailyCompletionData) {
  const existing = chartByCanvas.get(canvas);
  if (existing) existing.destroy();
  if (!window.Chart) return;

  const days = dailyCompletionData ?? [];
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

function metricCard(label, value, lucide, accent = "") {
  const accentClass = accent ? ` todo-dash__metric--${accent}` : "";
  return el("div", { className: `todo-dash__metric${accentClass}` }, [
    el("div", { className: "todo-dash__metric-icon" }, [iconEl(lucide)]),
    el("div", { className: "todo-dash__metric-body" }, [
      el("div", { className: "mini-stat__label", text: label }),
      el("div", { className: "mini-stat__value", text: String(value) }),
    ]),
  ]);
}

function workflowPanel(statusCounts) {
  const counts = statusCounts ?? {};
  const openTotal = (counts.todo ?? 0) + (counts.inProgress ?? 0);
  const inProgress = counts.inProgress ?? 0;
  const overload = openTotal > 0 && inProgress >= Math.max(3, Math.ceil(openTotal * 0.5));

  return el("section", { className: "todo-dash__panel" }, [
    el("h3", { className: "todo-dash__panel-title", text: "Phân bố workflow" }),
    el(
      "ul",
      { className: "todo-dash__status-list" },
      STATUS_ROWS.map(({ key, label }) => {
        const n = counts[key] ?? 0;
        const classes = [`todo-dash__status-row`, `todo-dash__status-row--${key}`];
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

export function buildTodoDashboardMetrics(report) {
  return [
    { label: "Hoàn thành hôm nay", value: report.completedToday ?? 0, icon: "check-circle-2", accent: "done" },
    { label: "Đã xếp hôm nay", value: report.scheduledToday ?? 0, icon: "calendar-days", accent: "rate" },
    { label: "Việc đang mở", value: report.openTotal ?? 0, icon: "circle-dashed", accent: "open" },
    { label: "Đang làm", value: report.inProgressTotal ?? 0, icon: "loader", accent: "progress" },
  ];
}

export function formatTodoStreakSubtitle(longest) {
  return `Tốt nhất: ${longest ?? 0} ngày có hoàn thành`;
}

function createSegmentedControl({ className, label, options, value, onChange }) {
  const buttons = new Map();
  const group = el("div", {
    className,
    role: "group",
    "aria-label": label,
  });

  for (const option of options) {
    const button = el("button", {
      className: `${className}-button`,
      type: "button",
      text: option.label,
      "aria-pressed": value === option.value ? "true" : "false",
      onClick: () => onChange(option.value),
    });
    buttons.set(option.value, button);
    group.append(button);
  }

  function update(nextValue) {
    for (const option of options) {
      const selected = option.value === nextValue;
      const button = buttons.get(option.value);
      button.classList.toggle(`${className}-button--active`, selected);
      button.setAttribute("aria-pressed", selected ? "true" : "false");
    }
  }

  update(value);
  return { element: group, update };
}

function createDashboardControls({ period, unit, onPeriodChange, onUnitChange }) {
  const periodControl = createSegmentedControl({
    className: "todo-dash__periods",
    label: "Khoảng thời gian Dashboard",
    options: PERIOD_OPTIONS,
    value: period,
    onChange: onPeriodChange,
  });
  const unitControl = createSegmentedControl({
    className: "todo-dash__units",
    label: "Đơn vị thời lượng",
    options: DURATION_UNIT_OPTIONS,
    value: unit,
    onChange: onUnitChange,
  });
  return {
    element: el("div", { className: "todo-dash__controls" }, [
      periodControl.element,
      unitControl.element,
    ]),
    update(nextPeriod, nextUnit) {
      periodControl.update(nextPeriod);
      unitControl.update(nextUnit);
    },
  };
}

function createSecondaryPanel(report) {
  const timeItems = new Map();
  const timeRow = el("div", { className: "todo-dash__time-row" });
  const values = [
    { period: "week", label: "Thời lượng tuần này", minutes: report.minutesThisWeek ?? 0 },
    { period: "month", label: "Thời lượng tháng này", minutes: report.minutesThisMonth ?? 0 },
  ];

  for (const value of values) {
    const valueEl = el("span", { className: "mini-stat__value" });
    const item = el("div", { className: "todo-dash__time-item" }, [
      el("span", { className: "mini-stat__label", text: value.label }),
      valueEl,
    ]);
    timeItems.set(value.period, { item, minutes: value.minutes, valueEl });
    timeRow.append(item);
  }

  const panel = el("section", { className: "todo-dash__secondary" }, [
    renderStreakHero(report.streak?.current ?? 0, {
      title: "STREAK TODO",
      subtitle: formatTodoStreakSubtitle(report.streak?.longest ?? 0),
    }),
    timeRow,
  ]);

  function update(period, unit) {
    for (const [itemPeriod, entry] of timeItems) {
      entry.valueEl.textContent = formatDurationMinutes(entry.minutes, unit);
      const selected = itemPeriod === period;
      entry.item.classList.toggle("todo-dash__time-item--active", selected);
      if (selected) entry.item.setAttribute("aria-current", "true");
      else entry.item.removeAttribute("aria-current");
    }
  }

  return { element: panel, update };
}

export async function mountTodoDashboardView(container, headerEl, isCurrent) {
  let removeThemeListener = null;
  let period = "week";
  let unit = "minutes";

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

  view.append(
    el(
      "div",
      { className: "todo-dash__metrics" },
      buildTodoDashboardMetrics(report).map(({ label, value, icon, accent }) =>
        metricCard(label, value, icon, accent),
      ),
    ),
  );

  const chartTitle = el("h3", { className: "todo-dash__panel-title", text: periodTitle(period) });
  const chartPanel = el("section", { className: "todo-dash__panel todo-dash__chart-panel" }, [
    chartTitle,
    el("div", { className: "todo-dash__chart-wrap chart-wrap" }, [el("canvas")]),
  ]);
  const secondary = createSecondaryPanel(report);
  let controls;
  const updateDashboard = () => {
    chartTitle.textContent = periodTitle(period);
    secondary.update(period, unit);
    controls.update(period, unit);
    const chartCanvas = view.querySelector(".todo-dash__chart-wrap canvas");
    if (chartCanvas) renderDailyThroughputBar(chartCanvas, periodData(report, period));
  };
  controls = createDashboardControls({
    period,
    unit,
    onPeriodChange: (nextPeriod) => {
      if (period === nextPeriod) return;
      period = nextPeriod;
      updateDashboard();
    },
    onUnitChange: (nextUnit) => {
      if (unit === nextUnit) return;
      unit = nextUnit;
      updateDashboard();
    },
  });

  const grid = el("div", { className: "todo-dash__grid" }, [
    chartPanel,
    workflowPanel(report.statusCounts),
    priorityPanel(report.highPriorityOpen),
    secondary.element,
  ]);
  view.append(controls.element, grid);

  updateDashboard();

  if (removeThemeListener) removeThemeListener();
  removeThemeListener = onThemeChange(() => {
    if (!isCurrent()) return;
    const chartCanvas = view.querySelector(".todo-dash__chart-wrap canvas");
    if (chartCanvas) renderDailyThroughputBar(chartCanvas, periodData(report, period));
  });

  queueMicrotask(() => window.lucide?.createIcons?.());
}
