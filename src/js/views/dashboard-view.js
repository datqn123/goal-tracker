import { el, clear, replaceElement } from "../core/dom.js";
import {
  currentYearMonth,
  daysRemainingLabel,
  dayBreakdownLabel,
  goalDateRangeLabel,
  goalTickPath,
} from "../core/format.js";
import { navigate } from "../core/router.js";
import { listGoalSummaries } from "../services/goals.js";
import { getGoalReport } from "../services/reports.js";
import { getLogsForMonth } from "../services/dailyLogs.js";
import { renderGoalTabs } from "../components/goal-tabs.js";
import { renderMonthNav } from "../components/month-nav.js";
import { renderTopbar } from "../components/topbar.js";
import { renderHeroProgress, updateHeroProgress } from "../components/goal-progress.js";
import { renderStreakHero } from "../components/streak-display.js";
import { renderWeeklyBar, renderHeatmap } from "../components/chart-widgets.js";
import { renderRecentNotes } from "../components/recent-notes.js";
import { onThemeChange } from "../core/theme.js";

export async function mountDashboardView(container, headerEl, goalId, isCurrent, options = {}) {
  const tickPath = options.tickPath ?? goalTickPath;
  const isReading = (goal) => (goal?.category ?? "general") === "reading";

  const dayMeta = (g) =>
    dayBreakdownLabel({
      done: g.doneDays ?? 0,
      missed: g.missedDays ?? 0,
      future: g.futureDays ?? 0,
    });

  const heroForGoal = (g) => {
    if (isReading(g) && g.targetMinutesTotal) {
      return {
        title: "TIẾN ĐỘ ĐỌC",
        subtitle: `${g.minutesRead ?? 0} / ${g.targetMinutesTotal} phút`,
        percent: g.progressPercent ?? 0,
        done: g.minutesRead ?? 0,
        total: g.targetMinutesTotal,
        extra: `${g.minutesThisWeek ?? 0} phút tuần này`,
        hint: null,
        meta: `${g.minutesRead ?? 0} / ${g.targetMinutesTotal} phút`,
        dayBreakdown: {
          done: g.doneDays ?? 0,
          missed: g.missedDays ?? 0,
          future: g.futureDays ?? 0,
        },
      };
    }
    return {
      title: isReading(g) ? "TIẾN ĐỘ ĐỌC" : "TIẾN ĐỘ MỤC TIÊU",
      subtitle: `${g.doneDays ?? 0} / ${g.totalDays ?? 0} ngày`,
      percent: g.progressPercent ?? 0,
      done: g.doneDays ?? 0,
      total: g.totalDays ?? 0,
      extra: daysRemainingLabel(g.daysRemaining ?? 0),
      hint: "Cả khoảng mục tiêu",
      meta: dayMeta(g),
    };
  };

  let { year, month } = currentYearMonth();
  let removeThemeListener = null;
  let weeklyChartData = null;
  let viewEl = null;
  let heroEl = null;
  let monthHeaderEl = null;
  let streakCardEl = null;
  let weeklyCardEl = null;
  let heatmapInnerEl = null;
  let notesCardEl = null;

  const buildHeader = (goal) => {
    clear(headerEl);
    headerEl.append(renderTopbar({
      title: goal.title,
      subtitle: goalDateRangeLabel(goal.startDate, goal.endDate),
    }));

    headerEl.append(renderGoalTabs({
      activeTab: "dashboard",
      onSelectTab: (tab) => {
        if (tab === "tick") navigate(tickPath(goalId));
      },
    }));
  };

  const ensureShell = (goal) => {
    if (viewEl) return;

    buildHeader(goal);
    clear(container);

    heroEl = renderHeroProgress(heroForGoal(goal));

    monthHeaderEl = el("div", { className: "view-header" }, [
      el("h2", { className: "section-title", text: "Báo cáo tháng" }),
      renderMonthNav({
        year,
        month,
        onChange: ({ year: y, month: m }) => {
          year = y;
          month = m;
          render();
        },
      }),
    ]);

    streakCardEl = el("div");
    weeklyCardEl = el("div", { className: "card card--wide" }, [
      el("div", { className: "card__title", text: "% hoàn thành theo tuần" }),
      el("div", { className: "chart-wrap" }, [
        el("canvas", { id: "weekly-chart" }),
      ]),
    ]);

    heatmapInnerEl = el("div", { id: "heatmap-host" });
    const heatmapCard = el("div", { className: "card" }, [
      el("div", { className: "card__title", text: "Heatmap tháng" }),
      heatmapInnerEl,
    ]);

    notesCardEl = el("div");

    const grid = el("div", { className: "dashboard-grid dashboard-grid--goal" }, [
      streakCardEl,
      weeklyCardEl,
      heatmapCard,
      notesCardEl,
    ]);

    viewEl = el("div", { className: "goal-view view-enter" }, [heroEl, monthHeaderEl, grid]);
    container.append(viewEl);
  };

  const patch = ({ goal, report, logs }) => {
    updateHeroProgress(heroEl, heroForGoal(goal));

    streakCardEl = replaceElement(streakCardEl, renderStreakHero(report.streak.current, {
      title: "STREAK",
      subtitle: `Dài nhất: ${report.streak.longest} ngày`,
    }));

    const headerNext = el("div", { className: "view-header" }, [
      el("h2", { className: "section-title", text: "Báo cáo tháng" }),
      renderMonthNav({
        year,
        month,
        onChange: ({ year: y, month: m }) => {
          year = y;
          month = m;
          render();
        },
      }),
    ]);
    monthHeaderEl = replaceElement(monthHeaderEl, headerNext);

    weeklyChartData = report.weeklyCompletion;
    const canvas = weeklyCardEl.querySelector("canvas");
    renderWeeklyBar(canvas, weeklyChartData);
    renderHeatmap(heatmapInnerEl, report.monthHeatmap);

    notesCardEl = replaceElement(notesCardEl, renderRecentNotes(logs));
  };

  const render = async () => {
    if (removeThemeListener) {
      removeThemeListener();
      removeThemeListener = null;
    }

    const summaries = await listGoalSummaries();
    const goal = summaries.find((g) => g.id === goalId);
    if (!goal) {
      throw new Error(`Không tìm thấy mục tiêu #${goalId}. Có thể đã bị xóa.`);
    }
    if (!isCurrent()) return;

    ensureShell(goal);

    const [report, logs] = await Promise.all([
      getGoalReport(goalId, year, month),
      getLogsForMonth(goalId, year, month),
    ]);
    if (!isCurrent()) return;
    patch({ goal, report, logs });

    removeThemeListener = onThemeChange(() => {
      if (!isCurrent() || !weeklyChartData) return;
      const chartCanvas = container.querySelector("#weekly-chart");
      if (chartCanvas) renderWeeklyBar(chartCanvas, weeklyChartData);
    });
  };

  try {
    await render();
  } catch (err) {
    if (!isCurrent()) return;
    clear(container);
    container.append(el("p", { className: "error-state", text: err.message }));
  }
}
