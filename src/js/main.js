import { el, clear } from "./core/dom.js";
import {
  overviewPath,
  readingBoardPath,
  readingDashboardPath,
  readingNewPath,
  readingBookTickPath,
  readingBookDashboardPath,
  goalTickPath,
  goalsNewPath,
  goalDashboardPath,
  todoBoardPath,
  todoDashboardPath,
} from "./core/format.js";
import { currentRoute, register, start, setRouteListener, navigate } from "./core/router.js";
import { listGoalSummaries, deleteGoal } from "./services/goals.js";
import { renderSidebar } from "./components/sidebar.js";
import { renderGoalsEmpty } from "./views/goals-view.js";
import { mountGoalCreate } from "./views/goal-create-view.js";
import { openGoalEditModal } from "./views/goal-edit-view.js";
import { mountTickView } from "./views/tick-view.js";
import { mountDashboardView } from "./views/dashboard-view.js";
import { mountOverviewView } from "./views/overview-view.js";
import { mountReadingBoardView } from "./views/reading-board-view.js";
import { mountReadingDashboardView } from "./views/reading-dashboard-view.js";
import { mountReadingCreate } from "./views/reading-create-view.js";
import { mountTodoBoardView } from "./views/todo-board-view.js";
import { mountTodoDashboardView } from "./views/todo-dashboard-view.js";
import { openConfirm } from "./components/confirm-dialog.js";
import { showError, showSuccess } from "./components/toast.js";
import { closeModal } from "./components/modal.js";
import { closeDayPopover } from "./components/day-popover.js";
import { initTheme } from "./core/theme.js";
import { renderThemeToggle } from "./components/theme-toggle.js";
import { openSettingsModal } from "./components/settings-modal.js";
import {
  shouldIgnoreTodosChangedEvent,
  shouldRefreshTodoRoute,
  shouldRemountOnTodoChange,
  runTodoBoardSoftRefresh,
} from "./todo-refresh-state.js";
import {
  isReminderAlarmOwnedEvent,
  shouldRemountMainOnReminderEvent,
} from "./reminder-event-policy.js";

initTheme();

const shell = {
  sidebarHost: null,
  headerEl: null,
  headerToolsEl: null,
  headerBodyEl: null,
  contentEl: null,
  goals: [],
  activeGoalId: null,
  activeNav: "overview",
  searchQuery: "",
};

let sidebarFetchId = 0;

async function refreshSidebar() {
  const fetchId = ++sidebarFetchId;
  try {
    const goals = await listGoalSummaries();
    if (fetchId !== sidebarFetchId) return;
    shell.goals = goals.filter((g) => (g.category ?? "general") !== "reading");
  } catch (err) {
    if (fetchId !== sidebarFetchId) return;
    showError(err.message);
    shell.goals = [];
  }
  if (fetchId !== sidebarFetchId) return;
  renderSidebarIntoHost();
}

function renderSidebarIntoHost() {
  clear(shell.sidebarHost);
  shell.sidebarHost.append(
    renderSidebar({
      goals: shell.goals,
      activeGoalId: shell.activeGoalId,
      activeNav: shell.activeNav,
      searchQuery: shell.searchQuery,
      onSearch: (q) => {
        shell.searchQuery = q;
        renderSidebarIntoHost();
      },
      onNavOverview: () => navigate(overviewPath()),
      onNavReading: () => navigate(readingBoardPath()),
      onNavTodo: () => navigate(todoBoardPath()),
      onGoalSelect: (id) => {
        shell.activeNav = "goal";
        navigate(goalTickPath(id));
      },
      onNewGoal: () => navigate(goalsNewPath()),
      onEdit: (goal) => {
        openGoalEditModal(goal, { onUpdated: refreshSidebar });
      },
      onDelete: (goal) => {
        openConfirm({
          title: "Xóa mục tiêu?",
          message: `Xóa "${goal.title}" và toàn bộ nhật ký? Hành động không thể hoàn tác.`,
          confirmLabel: "Xóa",
          onConfirm: async () => {
            try {
              await deleteGoal(goal.id);
              showSuccess("Đã xóa mục tiêu");
              if (shell.activeGoalId === goal.id) {
                navigate(overviewPath());
              }
              await refreshSidebar();
            } catch (err) {
              showError(err.message);
            }
          },
        });
      },
    }),
  );
}

function mountShell() {
  const root = document.getElementById("app-root");
  shell.sidebarHost = el("div", { className: "sidebar-host" });
  shell.headerToolsEl = el("div", { className: "main__header-tools" });
  shell.headerBodyEl = el("div", { className: "main__header-body" });
  shell.headerEl = el("div", { className: "main__header" }, [
    shell.headerToolsEl,
    shell.headerBodyEl,
  ]);
  shell.headerToolsEl.append(renderThemeToggle());
  shell.headerToolsEl.append(
    el("button", {
      className: "btn btn--ghost header-settings-btn",
      type: "button",
      title: "Cài đặt",
      text: "⚙",
      onClick: () => {
        openSettingsModal();
      },
    }),
  );
  shell.contentEl = el("div", { className: "main__content" });

  root.append(
    el("div", { className: "app-shell" }, [
      shell.sidebarHost,
      el("main", { className: "main" }, [shell.headerEl, shell.contentEl]),
    ]),
  );
}

register("overview", async (_route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = null;
  shell.activeNav = "overview";
  await refreshSidebar();
  if (!isCurrent()) return;
  clear(shell.headerBodyEl);
  clear(shell.contentEl);
  if (shell.goals.length === 0) {
    renderGoalsEmpty(shell.contentEl, () => navigate(goalsNewPath()));
    return;
  }
  await mountOverviewView(shell.contentEl, shell.headerBodyEl, isCurrent, {
    onSearch: (q) => {
      shell.searchQuery = q;
      renderSidebarIntoHost();
    },
  });
});

register("reading-board", async (_route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = null;
  shell.activeNav = "reading";
  await refreshSidebar();
  if (!isCurrent()) return;
  clear(shell.headerBodyEl);
  clear(shell.contentEl);
  await mountReadingBoardView(shell.contentEl, shell.headerBodyEl, isCurrent, {
    onNewBook: () => navigate(readingNewPath()),
    onOpenDashboard: () => navigate(readingDashboardPath()),
    onOpenBookTick: (id) => navigate(readingBookTickPath(id)),
    onOpenBookDashboard: (id) => navigate(readingBookDashboardPath(id)),
  });
});

register("reading-overview-dashboard", async (_route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = null;
  shell.activeNav = "reading";
  await refreshSidebar();
  if (!isCurrent()) return;
  clear(shell.headerBodyEl);
  clear(shell.contentEl);
  await mountReadingDashboardView(shell.contentEl, shell.headerBodyEl, isCurrent, {
    onBack: () => navigate(readingBoardPath()),
  });
});

register("todo-board", async (_route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = null;
  shell.activeNav = "todo";
  await refreshSidebar();
  if (!isCurrent()) return;
  clear(shell.headerBodyEl);
  clear(shell.contentEl);
  await mountTodoBoardView(shell.contentEl, shell.headerBodyEl, isCurrent);
});

register("todo-dashboard", async (_route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = null;
  shell.activeNav = "todo";
  await refreshSidebar();
  if (!isCurrent()) return;
  clear(shell.headerBodyEl);
  clear(shell.contentEl);
  await mountTodoDashboardView(shell.contentEl, shell.headerBodyEl, isCurrent);
});

register("reading-create", async (_route, isCurrent) => {
  shell.activeGoalId = null;
  shell.activeNav = "reading";
  await refreshSidebar();
  if (!isCurrent()) return;
  clear(shell.headerBodyEl);
  clear(shell.contentEl);
  await mountReadingCreate({
    onCreated: async (goalId) => {
      await refreshSidebar();
      navigate(readingBookTickPath(goalId));
    },
    onCancel: () => navigate(readingBoardPath()),
  });
});

register("goals", async (_route, isCurrent) => {
  navigate(overviewPath());
  if (!isCurrent()) return;
});

register("goal-create", async (_route, isCurrent) => {
  shell.activeGoalId = null;
  shell.activeNav = "overview";
  await refreshSidebar();
  if (!isCurrent()) return;
  clear(shell.headerBodyEl);
  clear(shell.contentEl);
  await mountGoalCreate({
    onCreated: async () => {
      await refreshSidebar();
      if (shell.goals.length > 0) {
        navigate(goalTickPath(shell.goals[0].id));
      }
    },
  });
});

register("tick", async (route, isCurrent) => {
  closeModal();
  shell.activeGoalId = route.goalId;
  shell.activeNav = "goal";
  await refreshSidebar();
  if (!isCurrent()) return;
  const goalSummary = shell.goals.find((g) => g.id === route.goalId);
  await mountTickView(shell.contentEl, shell.headerBodyEl, route.goalId, isCurrent, goalSummary);
});

register("dashboard", async (route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = route.goalId;
  shell.activeNav = "goal";
  await refreshSidebar();
  if (!isCurrent()) return;
  try {
    await mountDashboardView(shell.contentEl, shell.headerBodyEl, route.goalId, isCurrent);
  } catch (err) {
    if (isCurrent()) showError(err.message);
  }
});

register("reading-book-tick", async (route, isCurrent) => {
  closeModal();
  shell.activeGoalId = route.goalId;
  shell.activeNav = "reading";
  await refreshSidebar();
  if (!isCurrent()) return;
  const goalSummary = shell.goals.find((g) => g.id === route.goalId);
  await mountTickView(shell.contentEl, shell.headerBodyEl, route.goalId, isCurrent, goalSummary, {
    tickPath: readingBookTickPath,
    dashboardPath: readingBookDashboardPath,
  });
});

register("reading-book-dashboard", async (route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = route.goalId;
  shell.activeNav = "reading";
  await refreshSidebar();
  if (!isCurrent()) return;
  try {
    await mountDashboardView(shell.contentEl, shell.headerBodyEl, route.goalId, isCurrent, {
      tickPath: readingBookTickPath,
      dashboardPath: readingBookDashboardPath,
    });
  } catch (err) {
    if (isCurrent()) showError(err.message);
  }
});

setRouteListener((route) => {
  if (route.goalId) shell.activeGoalId = route.goalId;
  if (route.name === "overview") shell.activeNav = "overview";
  if (route.name.startsWith("reading")) shell.activeNav = "reading";
  if (route.name.startsWith("todo")) shell.activeNav = "todo";
});

async function listenForTodoChanges() {
  const { listen } = window.__TAURI__.event;
  // Keep todos-changed soft-refresh/remount as-is. Reminder events are owned by
  // the pre-declared reminder-alarm window — never remount or focus main for them.
  if (
    isReminderAlarmOwnedEvent("reminder-fired") &&
    shouldRemountMainOnReminderEvent("reminder-fired")
  ) {
    // Unreachable guard: documents the contract for future listeners.
    throw new Error("main must not remount on reminder-fired");
  }
  await listen("todos-changed", (event) => {
    if (shouldIgnoreTodosChangedEvent(event?.payload)) return;
    currentRoute()
      .then((route) => {
        if (!shouldRefreshTodoRoute(route.name)) return;
        if (shouldRemountOnTodoChange(route.name)) {
          navigate(location.hash);
          return;
        }
        const refresh = runTodoBoardSoftRefresh();
        if (refresh && typeof refresh.then === "function") {
          refresh.catch((err) => showError(err.message));
        }
      })
      .catch((err) => showError(err.message));
  });
}

window.addEventListener("unhandledrejection", (e) => {
  showError(e.reason?.message ?? "Đã xảy ra lỗi");
});

window.addEventListener("error", (e) => {
  showError(e.message ?? "Đã xảy ra lỗi");
});

mountShell();
listenForTodoChanges().catch((err) => showError(err.message));
refreshSidebar().then(() => {
  if (!location.hash || location.hash === "#/goals") {
    location.hash = "#/overview";
  }
  start();
});
