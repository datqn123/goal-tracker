import { el, clear } from "../core/dom.js";
import { currentYearMonth } from "../core/format.js";
import { goalTickPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { getOverviewReport } from "../services/reports.js";
import { renderMonthNav } from "../components/month-nav.js";
import { renderHeroProgress, renderProgressBar } from "../components/goal-progress.js";
import { renderWeeklyBar, renderYearHeatmap } from "../components/chart-widgets.js";
import { renderStreakHero, renderStreakBadge } from "../components/streak-display.js";
import { renderTopbar } from "../components/topbar.js";
import { renderStatusChip } from "../components/status-chip.js";
import { showError } from "../components/toast.js";
import { onThemeChange } from "../core/theme.js";

export async function mountOverviewView(container, headerEl, isCurrent, { onSearch }) {
  let { year, month } = currentYearMonth();
  let removeThemeListener = null;
  let weeklyChartData = null;

  const render = async () => {
    if (removeThemeListener) {
      removeThemeListener();
      removeThemeListener = null;
    }

    clear(headerEl);
    clear(container);
    container.append(el("p", { className: "loading-state", text: "Đang tải..." }));

    try {
      const report = await getOverviewReport(year, month);
      if (!isCurrent()) return;

      clear(headerEl);
      clear(container);

      headerEl.append(renderTopbar({
        title: "Tổng quan tiến độ",
        subtitle: "Theo dõi tất cả mục tiêu của bạn",
        onSearch,
      }));

      const hero = renderHeroProgress({
        title: "TIẾN ĐỘ TỔNG THỂ",
        subtitle: `${report.activeGoals} mục tiêu đang thực hiện`,
        percent: report.overallPercent,
        done: report.overallDoneDays,
        total: report.overallTotalDays,
        extra: `Hôm nay: ${report.todayDone}/${report.todayTotal}`,
        hint: null,
      });

      const streakHero = renderStreakHero(report.bestStreak.longest, {
        subtitle: `Hiện tại: ${report.bestStreak.current} ngày`,
      });

      const weeklyCard = el("div", { className: "card card--wide" }, [
        el("div", { className: "card__title", text: "Số ngày hoàn thành theo tuần" }),
        el("div", { className: "chart-wrap" }, [el("canvas")]),
      ]);

      const heatmapInner = el("div");
      const heatmapCard = el("div", { className: "card card--wide" }, [
        el("div", { className: "card__title", text: "Hoạt động trong năm" }),
        heatmapInner,
      ]);

      const analysisList = el("div", { className: "goal-analysis-list" });
      for (const g of report.goalCards) {
        const row = el("div", { className: "goal-analysis-item" }, [
          el("div", { className: "goal-analysis-item__head" }, [
            el("button", {
              className: "goal-analysis-item__title",
              type: "button",
              text: g.title,
              onClick: () => navigate(goalTickPath(g.goalId)),
            }),
            renderStatusChip(g.status),
          ]),
          renderProgressBar(g.progressPercent),
          el("span", { className: "goal-analysis-item__meta" }, [
            `${g.doneDays}/${g.totalDays} ngày · `,
            renderStreakBadge(g.currentStreak, { compact: true }),
          ]),
        ]);
        analysisList.append(row);
      }

      const analysisCard = el("div", { className: "card" }, [
        el("div", { className: "card__title", text: "PHÂN TÍCH MỤC TIÊU" }),
        analysisList,
      ]);

      const topGrid = el("div", { className: "overview-top-grid view-enter" }, [
        el("div", { className: "overview-top-grid__hero" }, [hero]),
        el("div", { className: "overview-top-grid__side" }, [streakHero]),
      ]);

      const monthNav = renderMonthNav({
        year,
        month,
        onChange: ({ year: y, month: m }) => { year = y; month = m; render(); },
      });

      container.append(
        el("div", { className: "view-header" }, [
          el("h2", { className: "section-title", text: "Báo cáo tháng" }),
          monthNav,
        ]),
        topGrid,
        el("div", { className: "dashboard-grid overview-charts" }, [weeklyCard, heatmapCard]),
        analysisCard,
      );

      weeklyChartData = report.weeklyCompletion;
      const canvas = weeklyCard.querySelector("canvas");
      renderWeeklyBar(canvas, weeklyChartData);
      renderYearHeatmap(heatmapInner, report.yearHeatmap);

      removeThemeListener = onThemeChange(() => {
        if (!isCurrent() || !weeklyChartData) return;
        const chartCanvas = container.querySelector(".overview-charts .chart-wrap canvas");
        if (chartCanvas) renderWeeklyBar(chartCanvas, weeklyChartData);
      });
    } catch (err) {
      if (!isCurrent()) return;
      clear(container);
      container.append(el("p", { className: "error-state", text: err.message }));
      showError(err.message);
    }
  };

  await render();
}
