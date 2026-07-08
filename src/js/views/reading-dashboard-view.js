import { el, clear } from "../core/dom.js";
import { renderTopbar } from "../components/topbar.js";
import { getReadingOverviewReport } from "../services/reports.js";
import { renderStreakHero } from "../components/streak-display.js";
import { renderWeeklyMinutesBar } from "../components/chart-widgets.js";

function statCard(label, value) {
  return el("div", { className: "card", style: "padding:16px;" }, [
    el("div", { className: "mini-stat__label", text: label }),
    el("div", { className: "mini-stat__value", text: String(value) }),
  ]);
}

export async function mountReadingDashboardView(container, headerEl, isCurrent, { onBack } = {}) {
  clear(headerEl);
  headerEl.append(renderTopbar({
    title: "Đọc sách — Dashboard",
    subtitle: "Tổng hợp tiến độ và streak",
  }));

  clear(container);
  const view = el("div", { className: "view" });
  container.append(view);

  const tools = el("div", { className: "view-header" }, [
    onBack
      ? el("button", { className: "btn btn--ghost", type: "button", text: "← Quay lại", onClick: onBack })
      : null,
  ].filter(Boolean));
  view.append(tools);

  let report;
  try {
    report = await getReadingOverviewReport();
  } catch (err) {
    if (isCurrent()) view.append(el("div", { className: "form-error", text: err.message ?? "Không tải được dashboard" }));
    return;
  }
  if (!isCurrent()) return;

  const statsRow = el("div", { style: "display:grid; gap:12px; grid-template-columns:repeat(auto-fit, minmax(180px, 1fr));" }, [
    statCard("Sách đã xong", report.booksCompleted ?? 0),
    statCard("Đang đọc", report.booksInProgress ?? 0),
    statCard("Phút tuần này", report.minutesThisWeek ?? 0),
    statCard("Phút tháng này", report.minutesThisMonth ?? 0),
  ]);

  const streakCard = el("div", { className: "card reading-dashboard__streak", style: "padding:16px; margin-top:12px;" }, [
    renderStreakHero(report.streak?.current ?? 0, {
      title: "STREAK ĐỌC SÁCH",
      subtitle: `Dài nhất: ${report.streak?.longest ?? 0} ngày`,
    }),
  ]);

  const weeklyCard = el("div", { className: "card", style: "padding:16px; margin-top:12px;" }, [
    el("h3", { className: "section-title", text: "Phút đọc trong tuần" }),
    el("div", { style: "height:220px; margin-top:12px;" }, [
      el("canvas", { id: "reading-weekly-bar" }),
    ]),
  ]);

  view.append(statsRow, streakCard, weeklyCard);

  const canvas = weeklyCard.querySelector("#reading-weekly-bar");
  if (canvas) renderWeeklyMinutesBar(canvas, report.dailyMinutesWeek ?? []);
}

