import { el, clear } from "../core/dom.js";

import { currentYearMonth, daysRemainingLabel, todayIso, weekStripBounds, monthBounds, mergeDateRanges } from "../core/format.js";

import { goalDashboardPath } from "../core/format.js";

import { navigate } from "../core/router.js";

import { getLogsForRange, upsertLog, deleteLog } from "../services/dailyLogs.js";

import { renderGoalTabs } from "../components/goal-tabs.js";

import { renderMonthNav } from "../components/month-nav.js";

import { renderCalendarGrid } from "../components/calendar-grid.js";

import { openDayPopover, closeDayPopover } from "../components/day-popover.js";

import { renderTodayCheckin } from "../components/today-checkin.js";

import { renderWeekStrip } from "../components/week-strip.js";

import { renderHeroProgress } from "../components/goal-progress.js";

import { renderTopbar } from "../components/topbar.js";

import { showError } from "../components/toast.js";



export async function mountTickView(container, headerEl, goalId, isCurrent, goalSummary) {

  let { year, month } = currentYearMonth();

  let goal = goalSummary ?? null;

  let logsByDate = {};



  const loadLogs = async () => {

    if (!goal) {

      throw new Error("Không tìm thấy mục tiêu");

    }



    const range = mergeDateRanges(weekStripBounds(), monthBounds(year, month));

    const logs = await getLogsForRange(goalId, range.fromDate, range.toDate);

    if (!isCurrent()) return false;

    logsByDate = Object.fromEntries(logs.map((l) => [l.logDate, l]));

    return true;

  };



  const saveLog = async (date, { status, note }) => {

    await upsertLog({ goalId, logDate: date, status, note });

  };



  const render = async () => {

    const ok = await loadLogs();

    if (!ok) return;



    clear(headerEl);

    clear(container);

    closeDayPopover();



    headerEl.append(renderTopbar({

      title: goal.title,

      subtitle: goal.description || daysRemainingLabel(goal.daysRemaining),

    }));



    headerEl.append(renderGoalTabs({

      activeTab: "tick",

      onSelectTab: (tab) => {

        if (tab === "dashboard") navigate(goalDashboardPath(goalId));

      },

    }));



    const hero = renderHeroProgress({

      title: "TIẾN ĐỘ MỤC TIÊU",

      subtitle: `${goal.doneDays} / ${goal.totalDays} ngày hoàn thành`,

      percent: goal.progressPercent,

      done: goal.doneDays,

      total: goal.totalDays,

      extra: daysRemainingLabel(goal.daysRemaining),

    });



    const todayLog = logsByDate[todayIso()];

    const checkin = renderTodayCheckin({

      todayLog,

      onSave: async (data) => {

        try {

          await saveLog(todayIso(), data);

          await render();

        } catch (err) {

          showError(err.message);

        }

      },

    });



    const weekStrip = renderWeekStrip({

      logsByDate,

      onDayClick: (date) => {

        const log = logsByDate[date];

        openDayPopover({

          date,

          log,

          clientX: window.innerWidth / 2,

          clientY: window.innerHeight / 2,

          onSave: async (data) => {

            try {

              await saveLog(date, data);

              await render();

            } catch (err) {

              showError(err.message);

            }

          },

          onDelete: async () => {

            try {

              await deleteLog(goalId, date);

              await render();

            } catch (err) {

              showError(err.message);

            }

          },

        });

      },

    });



    const checkinRow = el("div", { className: "tick-checkin-row" }, [checkin, weekStrip]);



    const calendarHeader = el("div", { className: "view-header" }, [

      el("h2", { className: "section-title", text: "Lịch tháng" }),

      renderMonthNav({

        year,

        month,

        onChange: ({ year: y, month: m }) => { year = y; month = m; render(); },

      }),

    ]);



    const calendar = renderCalendarGrid({

      year,

      month,

      goalStart: goal.startDate,

      goalEnd: goal.endDate,

      logsByDate,

      onDayClick: (date, e) => {

        openDayPopover({

          date,

          log: logsByDate[date],

          clientX: e.clientX,

          clientY: e.clientY,

          onSave: async (data) => {

            try {

              await saveLog(date, data);

              await render();

            } catch (err) {

              showError(err.message);

            }

          },

          onDelete: async () => {

            try {

              await deleteLog(goalId, date);

              await render();

            } catch (err) {

              showError(err.message);

            }

          },

        });

      },

    });



    if (!isCurrent()) return;

    container.append(hero, checkinRow, calendarHeader, calendar);

  };



  try {

    await render();

  } catch (err) {

    if (!isCurrent()) return;

    clear(container);

    container.append(el("p", { text: err.message }));

  }

}

