import { el } from "../core/dom.js";
import { formatDateShort, daysRemainingLabel } from "../core/format.js";
import { renderStatusChip } from "./status-chip.js";
import { renderProgressBar } from "./goal-progress.js";
import { renderStreakBadge } from "./streak-display.js";

function iconBtn(label, className, onClick) {
  const btn = el("button", {
    className: `btn btn--icon sidebar-goal__action ${className}`,
    type: "button",
    title: label,
    text: label === "Sửa" ? "✎" : "🗑",
  });
  btn.addEventListener("click", (e) => {
    e.stopPropagation();
    onClick();
  });
  return btn;
}

function renderGoalCard(goal, { activeGoalId, onGoalSelect, onEdit, onDelete }) {
  const card = el("div", {
    className: `sidebar-goal${goal.id === activeGoalId ? " sidebar-goal--active" : ""}`,
  });

  const body = el("div", { className: "sidebar-goal__body" }, [
    el("div", { className: "sidebar-goal__head" }, [
      el("span", { className: "sidebar-goal__title", text: goal.title }),
      renderStatusChip(goal.status),
    ]),
    el("span", { className: "sidebar-goal__dates", text: `${formatDateShort(goal.startDate)} → ${formatDateShort(goal.endDate)}` }),
    renderProgressBar(goal.progressPercent),
    el("div", { className: "sidebar-goal__meta" }, [
      renderStreakBadge(goal.currentStreak ?? 0, { compact: true }),
      el("span", { text: daysRemainingLabel(goal.daysRemaining) }),
    ]),
  ]);

  const actions = el("div", { className: "sidebar-goal__actions" }, [
    iconBtn("Sửa", "sidebar-goal__edit", () => onEdit(goal)),
    iconBtn("Xóa", "sidebar-goal__delete", () => onDelete(goal)),
  ]);

  card.append(body, actions);
  body.addEventListener("click", () => onGoalSelect(goal.id));
  return card;
}

export function renderSidebar({
  goals,
  activeGoalId,
  activeNav,
  searchQuery,
  onSearch,
  onNavOverview,
  onNavReading,
  onNavTodo,
  onGoalSelect,
  onNewGoal,
  onEdit,
  onDelete,
}) {
  const search = el("input", {
    className: "input sidebar__search",
    type: "search",
    placeholder: "Tìm kiếm mục tiêu...",
    value: searchQuery ?? "",
  });
  search.addEventListener("input", () => onSearch(search.value.trim().toLowerCase()));

  const filtered = (goals ?? []).filter((g) =>
    !searchQuery || g.title.toLowerCase().includes(searchQuery),
  );

  const list = el("div", { className: "sidebar__goals" });
  if (filtered.length === 0) {
    list.append(el("p", { className: "sidebar__empty", text: "Chưa có mục tiêu phù hợp." }));
  } else {
    for (const goal of filtered) {
      list.append(renderGoalCard(goal, { activeGoalId, onGoalSelect, onEdit, onDelete }));
    }
  }

  const nav = el("nav", { className: "sidebar__nav" }, [
    el("button", {
      className: `sidebar__nav-item${activeNav === "overview" ? " sidebar__nav-item--active" : ""}`,
      type: "button",
      onClick: onNavOverview,
    }, [
      el("span", { className: "sidebar__nav-icon", text: "📊" }),
      el("span", { text: "Tổng quan" }),
    ]),
    el("button", {
      className: `sidebar__nav-item${activeNav === "reading" ? " sidebar__nav-item--active" : ""}`,
      type: "button",
      onClick: onNavReading,
    }, [
      el("span", { className: "sidebar__nav-icon", text: "📚" }),
      el("span", { text: "Đọc sách" }),
    ]),
    el("button", {
      className: `sidebar__nav-item${activeNav === "todo" ? " sidebar__nav-item--active" : ""}`,
      type: "button",
      onClick: onNavTodo,
    }, [
      el("span", { className: "sidebar__nav-icon", text: "☑" }),
      el("span", { text: "Todo" }),
    ]),
  ]);

  return el("aside", { className: "sidebar" }, [
    el("div", { className: "sidebar__brand-block" }, [
      el("div", { className: "sidebar__brand", text: "Goal Tracker" }),
      el("div", { className: "sidebar__tagline", text: "Productivity Workspace" }),
    ]),
    nav,
    el("button", { className: "btn btn--primary sidebar__add", text: "+ Thêm mục tiêu", onClick: onNewGoal }),
    el("div", { className: "sidebar__section-label", text: "MỤC TIÊU" }),
    search,
    list,
  ]);
}
