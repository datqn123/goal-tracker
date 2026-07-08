import { el, clear } from "../core/dom.js";
import { readingDashboardPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { listReadingGoalSummaries } from "../services/goals.js";
import { renderTopbar } from "../components/topbar.js";
import { renderStatusChip } from "../components/status-chip.js";
import { renderProgressBar } from "../components/goal-progress.js";
import { renderStreakBadge } from "../components/streak-display.js";

function progressLabel(goal) {
  if (goal.targetMinutesTotal) {
    return `${goal.minutesRead ?? 0} / ${goal.targetMinutesTotal} phút`;
  }
  return `${goal.minutesThisWeek ?? 0} phút tuần này`;
}

function renderBookRow(goal, { onOpenBookTick, onOpenBookDashboard }) {
  return el("div", { className: "card reading-board__row" }, [
    el("div", { className: "reading-board__body" }, [
      el("div", { className: "reading-board__head" }, [
        el("div", { className: "reading-board__title-row" }, [
          el("span", { className: "sidebar-goal__title", text: goal.title }),
          renderStatusChip(goal.status),
        ]),
        renderStreakBadge(goal.currentStreak ?? 0, { compact: true }),
      ]),
      el("span", { className: "reading-board__meta", text: progressLabel(goal) }),
      el("div", { className: "reading-board__progress" }, [renderProgressBar(goal.progressPercent ?? 0)]),
      el("div", { className: "reading-board__actions" }, [
        el("button", { className: "btn btn--primary", type: "button", text: "Tick", onClick: () => onOpenBookTick(goal.id) }),
        el("button", { className: "btn btn--ghost", type: "button", text: "Dashboard", onClick: () => onOpenBookDashboard(goal.id) }),
      ]),
    ]),
  ]);
}

export async function mountReadingBoardView(container, headerEl, isCurrent, actions) {
  let searchQuery = "";
  let statusFilter = "all";

  clear(headerEl);
  headerEl.append(renderTopbar({
    title: "Đọc sách",
    subtitle: "Bảng giám sát các cuốn sách bạn đang theo dõi",
  }));

  clear(container);
  const wrapper = el("div", { className: "view reading-board" });
  container.append(wrapper);

  const listHost = el("div", { className: "reading-board__list" });

  const renderList = (books) => {
    clear(listHost);
    const filtered = books.filter((g) => {
      const matchesSearch = !searchQuery || g.title.toLowerCase().includes(searchQuery);
      const matchesStatus = statusFilter === "all" || g.status === statusFilter;
      return matchesSearch && matchesStatus;
    });

    if (filtered.length === 0) {
      listHost.append(el("p", { className: "sidebar__empty", text: "Không có sách phù hợp bộ lọc." }));
      return;
    }

    for (const book of filtered) {
      listHost.append(renderBookRow(book, actions));
    }
  };

  const searchInput = el("input", {
    className: "input reading-board__search",
    type: "search",
    placeholder: "Tìm sách...",
  });
  searchInput.addEventListener("input", () => {
    searchQuery = searchInput.value.trim().toLowerCase();
    renderList(wrapper._books ?? []);
  });

  const filterSelect = el("select", { className: "input reading-board__filter" }, [
    el("option", { value: "all", text: "Tất cả" }),
    el("option", { value: "active", text: "Đang đọc" }),
    el("option", { value: "completed", text: "Đã xong" }),
    el("option", { value: "upcoming", text: "Sắp bắt đầu" }),
  ]);
  filterSelect.addEventListener("change", () => {
    statusFilter = filterSelect.value;
    renderList(wrapper._books ?? []);
  });

  const tools = el("div", { className: "view-header reading-board__toolbar" }, [
    el("div", { className: "reading-board__toolbar-actions" }, [
      el("button", { className: "btn btn--primary", type: "button", text: "+ Thêm sách", onClick: actions.onNewBook }),
      el("button", {
        className: "btn btn--ghost",
        type: "button",
        text: "Dashboard tổng hợp",
        onClick: actions.onOpenDashboard ?? (() => navigate(readingDashboardPath())),
      }),
    ]),
    el("div", { className: "reading-board__toolbar-filters" }, [searchInput, filterSelect]),
  ]);
  wrapper.append(tools, listHost);

  let books = [];
  try {
    books = await listReadingGoalSummaries();
  } catch (err) {
    if (isCurrent()) listHost.append(el("div", { className: "form-error", text: err.message ?? "Không tải được danh sách sách" }));
    return;
  }
  if (!isCurrent()) return;

  wrapper._books = books;
  if (books.length === 0) {
    listHost.append(el("p", { className: "sidebar__empty", text: "Chưa có sách nào. Hãy thêm một cuốn để bắt đầu." }));
    return;
  }

  renderList(books);
}
