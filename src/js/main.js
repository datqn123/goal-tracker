import { el, clear } from "./core/dom.js";
import {
  overviewPath,
  goalTickPath,
  goalsNewPath,
  goalDashboardPath,
} from "./core/format.js";
import { register, start, setRouteListener, navigate } from "./core/router.js";
import { listGoalSummaries, deleteGoal } from "./services/goals.js";
import { renderSidebar } from "./components/sidebar.js";
import { renderGoalsEmpty } from "./views/goals-view.js";
import { mountGoalCreate } from "./views/goal-create-view.js";
import { openGoalEditModal } from "./views/goal-edit-view.js";
import { mountTickView } from "./views/tick-view.js";
import { mountDashboardView } from "./views/dashboard-view.js";
import { mountOverviewView } from "./views/overview-view.js";
import { openConfirm } from "./components/confirm-dialog.js";
import { showError, showSuccess } from "./components/toast.js";
import { closeModal } from "./components/modal.js";
import { closeDayPopover } from "./components/day-popover.js";

const shell = {
  sidebarHost: null,
  headerEl: null,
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
    shell.goals = goals;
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
  shell.sidebarHost = el("div");
  shell.headerEl = el("div", { className: "main__header" });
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
  clear(shell.headerEl);
  clear(shell.contentEl);
  if (shell.goals.length === 0) {
    renderGoalsEmpty(shell.contentEl, () => navigate(goalsNewPath()));
    return;
  }
  await mountOverviewView(shell.contentEl, shell.headerEl, isCurrent, {
    onSearch: (q) => {
      shell.searchQuery = q;
      renderSidebarIntoHost();
    },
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
  clear(shell.headerEl);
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
  await mountTickView(shell.contentEl, shell.headerEl, route.goalId, isCurrent, goalSummary);
});

register("dashboard", async (route, isCurrent) => {
  closeModal();
  closeDayPopover();
  shell.activeGoalId = route.goalId;
  shell.activeNav = "goal";
  await refreshSidebar();
  if (!isCurrent()) return;
  try {
    await mountDashboardView(shell.contentEl, shell.headerEl, route.goalId, isCurrent);
  } catch (err) {
    if (isCurrent()) showError(err.message);
  }
});

setRouteListener((route) => {
  if (route.goalId) shell.activeGoalId = route.goalId;
  if (route.name === "overview") shell.activeNav = "overview";
});

window.addEventListener("unhandledrejection", (e) => {
  showError(e.reason?.message ?? "Đã xảy ra lỗi");
});

window.addEventListener("error", (e) => {
  showError(e.message ?? "Đã xảy ra lỗi");
});

mountShell();
refreshSidebar().then(() => {
  if (!location.hash || location.hash === "#/goals") {
    location.hash = "#/overview";
  }
  start();
});
