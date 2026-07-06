import { el, clear } from "../core/dom.js";
import { currentYearMonth } from "../core/format.js";
import { goalTickPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { getGoal } from "../services/goals.js";
import { getGoalReport } from "../services/reports.js";
import { renderGoalTabs } from "../components/goal-tabs.js";
import { renderMonthNav } from "../components/month-nav.js";
import { renderTopbar } from "../components/topbar.js";
import { renderStreakCard, renderWeeklyBar, renderHeatmap } from "../components/chart-widgets.js";

export async function mountDashboardView(container, headerEl, goalId, isCurrent) {
  let { year, month } = currentYearMonth();

  const render = async () => {
    clear(headerEl);
    clear(container);

    const goal = await getGoal(goalId);
    if (!isCurrent()) return;

    headerEl.append(renderTopbar({
      title: goal.title,
      subtitle: "Báo cáo chi tiết mục tiêu",
    }));

    headerEl.append(renderGoalTabs({
      activeTab: "dashboard",
      onSelectTab: (tab) => {
        if (tab === "tick") navigate(goalTickPath(goalId));
      },
    }));

    const report = await getGoalReport(goalId, year, month);
    if (!isCurrent()) return;

    const header = el("div", { className: "view-header" }, [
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

    const streakCard = renderStreakCard(report.streak.current, report.streak.longest);

    const weeklyCard = el("div", { className: "card card--wide" }, [
      el("div", { className: "card__title", text: "% hoàn thành theo tuần" }),
      el("div", { className: "chart-wrap" }, [
        el("canvas", { id: "weekly-chart" }),
      ]),
    ]);

    const heatmapInner = el("div", { id: "heatmap-host" });
    const heatmapCard = el("div", { className: "card" }, [
      el("div", { className: "card__title", text: "Heatmap tháng" }),
      heatmapInner,
    ]);

    const grid = el("div", { className: "dashboard-grid" }, [
      streakCard,
      weeklyCard,
      heatmapCard,
    ]);

    container.append(header, grid);

    const canvas = weeklyCard.querySelector("canvas");
    renderWeeklyBar(canvas, report.weeklyCompletion);
    renderHeatmap(heatmapInner, report.monthHeatmap);
  };

  await render();
}
