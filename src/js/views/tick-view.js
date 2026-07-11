import { el, clear, replaceElement } from "../core/dom.js";
import {
  currentYearMonth,
  daysRemainingLabel,
  dayBreakdownLabel,
  goalDateRangeLabel,
  todayIso,
  weekStripBounds,
  monthBounds,
  mergeDateRanges,
  countWeekProgress,
  goalDashboardPath,
} from "../core/format.js";
import { navigate } from "../core/router.js";
import { getLogsForRange, upsertLog, deleteLog } from "../services/dailyLogs.js";
import { renderGoalTabs } from "../components/goal-tabs.js";
import { renderMonthNav } from "../components/month-nav.js";
import { renderCalendarGrid } from "../components/calendar-grid.js";
import { openDayPopover, closeDayPopover } from "../components/day-popover.js";
import { renderTodayCheckin } from "../components/today-checkin.js";
import { renderWeekStrip } from "../components/week-strip.js";
import { renderHeroProgress, updateHeroProgress } from "../components/goal-progress.js";
import { renderMiniStats } from "../components/mini-stats.js";
import { renderTopbar } from "../components/topbar.js";
import { showError } from "../components/toast.js";
import { listGoalSummaries } from "../services/goals.js";

export async function mountTickView(container, headerEl, goalId, isCurrent, goalSummary, options = {}) {
  const tickPath = options.tickPath ?? ((id) => `#/goal/${id}/tick`);
  const dashboardPath = options.dashboardPath ?? goalDashboardPath;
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
  let goal = goalSummary ?? null;
  let logsByDate = {};
  let activeTimer = null;

  let viewEl = null;
  let heroEl = null;
  let miniStatsEl = null;
  let checkinEl = null;
  let weekStripEl = null;
  let calendarHeaderEl = null;
  let calendarEl = null;

  const ensureGoal = async () => {
    if (goal) return true;
    const summaries = await listGoalSummaries();
    goal = summaries.find((g) => g.id === goalId) ?? null;
    return Boolean(goal);
  };

  const loadLogs = async () => {
    if (!(await ensureGoal())) throw new Error("Không tìm thấy mục tiêu");

    const range = mergeDateRanges(weekStripBounds(), monthBounds(year, month));
    const logs = await getLogsForRange(goalId, range.fromDate, range.toDate);
    if (!isCurrent()) return false;
    logsByDate = Object.fromEntries(logs.map((l) => [l.logDate, l]));
    return true;
  };

  const saveLog = async (date, { status, note, durationMinutes }) => {
    await upsertLog({ goalId, logDate: date, status, note, durationMinutes });
  };

  const refreshGoalSummary = async () => {
    const summaries = await listGoalSummaries();
    const next = summaries.find((g) => g.id === goalId);
    if (next) goal = next;
  };

  const buildHeader = () => {
    clear(headerEl);
    headerEl.append(renderTopbar({
      title: goal.title,
      subtitle: goalDateRangeLabel(goal.startDate, goal.endDate),
    }));

    headerEl.append(renderGoalTabs({
      activeTab: "tick",
      onSelectTab: (tab) => {
        if (tab === "dashboard") navigate(dashboardPath(goalId));
      },
    }));
  };

  const buildWeekStrip = (render) => renderWeekStrip({
    logsByDate,
    onDayClick: (date) => {
      const log = logsByDate[date];
      openDayPopover({
        date,
        log,
        showMinutes: isReading(goal),
        clientX: window.innerWidth / 2,
        clientY: window.innerHeight / 2,
        onSave: async (data) => {
          try {
            await saveLog(date, data);
            await render({ refreshGoalStats: true, changedDate: date });
          } catch (err) {
            showError(err.message);
          }
        },
        onDelete: async () => {
          try {
            await deleteLog(goalId, date);
            await render({ refreshGoalStats: true, changedDate: date });
          } catch (err) {
            showError(err.message);
          }
        },
      });
    },
  });

  const buildCalendarHeader = (render) => el("div", { className: "view-header" }, [
    el("h2", { className: "section-title", text: "Lịch tháng" }),
    renderMonthNav({
      year,
      month,
      onChange: ({ year: y, month: m }) => {
        year = y;
        month = m;
        render({ monthChanged: true });
      },
    }),
  ]);

  const buildCalendar = (render) => renderCalendarGrid({
    year,
    month,
    goalStart: goal.startDate,
    goalEnd: goal.endDate,
    logsByDate,
    onDayClick: (date, e) => {
      openDayPopover({
        date,
        log: logsByDate[date],
        showMinutes: isReading(goal),
        clientX: e.clientX,
        clientY: e.clientY,
        onSave: async (data) => {
          try {
            await saveLog(date, data);
            await render({ refreshGoalStats: true, changedDate: date });
          } catch (err) {
            showError(err.message);
          }
        },
        onDelete: async () => {
          try {
            await deleteLog(goalId, date);
            await render({ refreshGoalStats: true, changedDate: date });
          } catch (err) {
            showError(err.message);
          }
        },
      });
    },
  });

  const patchHero = () => {
    const hero = heroForGoal(goal);
    updateHeroProgress(heroEl, hero);
  };

  const patchMiniStats = () => {
    const { done: weekDone, total: weekTotal } = countWeekProgress(
      logsByDate,
      goal.startDate,
      goal.endDate,
    );
    const next = renderMiniStats({
      streak: goal.currentStreak ?? 0,
      daysRemaining: goal.daysRemaining,
      weekDone,
      weekTotal,
    });
    miniStatsEl = replaceElement(miniStatsEl, next);
  };

  const patchWeekStrip = (render) => {
    const next = buildWeekStrip(render);
    weekStripEl = replaceElement(weekStripEl, next);
  };

  const patchCalendar = (render) => {
    calendarHeaderEl = replaceElement(calendarHeaderEl, buildCalendarHeader(render));
    calendarEl = replaceElement(calendarEl, buildCalendar(render));
  };

  const patchCheckin = (render, { allowTimerReset }) => {
    activeTimer?.stopTimer?.();
    activeTimer = null;
    const todayLog = logsByDate[todayIso()];
    const next = renderTodayCheckin({
      todayLog,
      onSave: async (data) => {
        try {
          await saveLog(todayIso(), data);
          await render({ refreshGoalStats: true, allowTimerReset: true, changedDate: todayIso() });
        } catch (err) {
          showError(err.message);
        }
      },
    });
    checkinEl = replaceElement(checkinEl, next);
    activeTimer = checkinEl.timerWidget;
  };

  const buildShell = (render) => {
    buildHeader();
    closeDayPopover();

    heroEl = renderHeroProgress(heroForGoal(goal));

    miniStatsEl = el("div");
    checkinEl = el("div");
    weekStripEl = el("div");
    const checkinRow = el("div", { className: "tick-checkin-row" }, [checkinEl, weekStripEl]);

    calendarHeaderEl = el("div");
    calendarEl = el("div");

    viewEl = el("div", { className: "goal-view tick-view view-enter" }, [
      heroEl,
      miniStatsEl,
      checkinRow,
      calendarHeaderEl,
      calendarEl,
    ]);

    container.append(viewEl);

    patchMiniStats();
    patchWeekStrip(render);
    patchCalendar(render);
    patchCheckin(render, { allowTimerReset: true });
  };

  const render = async ({ monthChanged = false, refreshGoalStats = false, allowTimerReset = false, changedDate = null } = {}) => {
    const ok = await loadLogs();
    if (!ok) return;
    if (!isCurrent()) return;

    if (!viewEl) {
      clear(container);
      buildShell(render);
      return;
    }

    if (monthChanged) {
      patchCalendar(render);
      patchWeekStrip(render);
      patchMiniStats();
      patchHero();
      return;
    }

    if (refreshGoalStats) {
      await refreshGoalSummary();
      patchWeekStrip(render);
      patchMiniStats();
      patchHero();
      patchCalendar(render);
      if (changedDate === todayIso()) {
        patchCheckin(render, { allowTimerReset });
      }
    }
  };

  try {
    await render({ allowTimerReset: true });
  } catch (err) {
    if (!isCurrent()) return;
    clear(container);
    container.append(el("p", { text: err.message }));
  }
}
