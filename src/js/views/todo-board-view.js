import { el, clear } from "../core/dom.js";
import { todayIso, todoDashboardPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { openModal, closeModal } from "../components/modal.js";
import { openConfirm } from "../components/confirm-dialog.js";
import { renderTopbar } from "../components/topbar.js";
import { showError, showSuccess } from "../components/toast.js";
import { createDateInput } from "../components/date-input.js";
import { renderKanbanBoard } from "../components/todo-kanban.js";
import {
  filterTodosByScope,
  groupTodosByStatus,
  matchesTodoQuery,
} from "../components/todo-kanban-state.js";
import {
  completeTodo,
  createTodo,
  deleteTodo,
  getOverlayPinned,
  listKanbanTodos,
  moveTodo,
  reopenTodo,
  scheduleTodo,
  setOverlayPinned,
  unscheduleTodo,
  updateTodo,
} from "../services/todos.js";

const SCOPE_OPTIONS = [
  { value: "today", label: "Hôm nay" },
  { value: "week", label: "Tuần này" },
  { value: "all", label: "Tất cả" },
];

function iconEl(name) {
  return el("i", { "data-lucide": name, "aria-hidden": "true" });
}

function iconButton({ lucide, title, onClick, className = "" }) {
  return el(
    "button",
    {
      className: `btn btn--ghost btn--icon todo-board__icon-btn${className ? ` ${className}` : ""}`,
      type: "button",
      title,
      "aria-label": title,
      onClick,
    },
    [iconEl(lucide)],
  );
}

function openEditModal(todo, onSaved) {
  const titleInput = el("input", {
    className: "input",
    type: "text",
    value: todo.title ?? "",
  });
  const notesInput = el("textarea", {
    className: "input",
    rows: 3,
  });
  notesInput.value = todo.notes ?? "";

  const priorityInput = el("select", { className: "input" }, [
    el("option", { value: "high", text: "Cao" }),
    el("option", { value: "medium", text: "Trung bình" }),
    el("option", { value: "low", text: "Thấp" }),
  ]);
  const currentPriority = ["high", "medium", "low"].includes(todo.priority)
    ? todo.priority
    : "medium";
  priorityInput.value = currentPriority;

  const scheduleInput = createDateInput({
    valueIso: todo.scheduleDate ?? "",
    placeholder: "DD/MM/YYYY (tuỳ chọn)",
  });
  const initialSchedule = todo.scheduleDate ?? null;

  const form = el("div", { className: "todo-edit-form" }, [
    el("label", { className: "field" }, [
      el("span", { className: "field__label", text: "Tiêu đề" }),
      titleInput,
    ]),
    el("label", { className: "field" }, [
      el("span", { className: "field__label", text: "Ghi chú" }),
      notesInput,
    ]),
    el("label", { className: "field" }, [
      el("span", { className: "field__label", text: "Độ ưu tiên" }),
      priorityInput,
    ]),
    el("label", { className: "field" }, [
      el("span", { className: "field__label", text: "Lịch (tuỳ chọn)" }),
      scheduleInput,
    ]),
    el("div", { className: "todo-edit-form__actions" }, [
      el("button", {
        className: "btn btn--ghost",
        type: "button",
        text: "Hủy",
        onClick: () => closeModal(),
      }),
      el("button", {
        className: "btn btn--primary",
        type: "button",
        text: "Lưu",
        onClick: async () => {
          const rawSchedule = scheduleInput.value.trim();
          const nextSchedule = rawSchedule ? scheduleInput.getIsoValue() : null;
          if (rawSchedule && !nextSchedule) {
            showError("Ngày lịch không hợp lệ (DD/MM/YYYY)");
            return;
          }
          try {
            await updateTodo(todo.id, {
              title: titleInput.value.trim(),
              notes: notesInput.value.trim(),
              priority: priorityInput.value,
            });
            if (nextSchedule !== initialSchedule) {
              if (nextSchedule) await scheduleTodo(todo.id, nextSchedule);
              else await unscheduleTodo(todo.id);
            }
            closeModal();
            showSuccess("Đã cập nhật todo");
            await onSaved();
          } catch (err) {
            showError(err.message);
          }
        },
      }),
    ]),
  ]);
  openModal("Sửa todo", form);
  titleInput.focus();
}

export async function mountTodoBoardView(container, headerEl, isCurrent) {
  let query = "";
  let scope = "all";
  let allTodos = [];
  let groups = groupTodosByStatus([]);
  let pinned = false;

  clear(headerEl);
  headerEl.append(
    renderTopbar({
      title: "Todo",
      subtitle: "Bảng Kanban — kéo thả theo trạng thái",
      searchPlaceholder: "Tìm todo theo tiêu đề hoặc ghi chú...",
      onSearch: (value) => {
        query = value;
        renderBoard();
      },
    }),
  );

  clear(container);
  const view = el("div", { className: "view todo-board" });
  container.append(view);

  const titleInput = el("input", {
    className: "input",
    type: "text",
    placeholder: "Thêm todo mới...",
  });
  const pinBtn = iconButton({
    lucide: "pin",
    title: "Ghim overlay",
    onClick: async () => {
      try {
        pinned = await setOverlayPinned(!pinned);
        updatePinButton();
        showSuccess(pinned ? "Đã ghim overlay" : "Đã gỡ overlay");
      } catch (err) {
        showError(err.message);
      }
    },
  });

  const scopeGroup = el("div", {
    className: "todo-board__scopes",
    role: "group",
    "aria-label": "Phạm vi lịch",
  });
  const scopeButtons = {};
  for (const option of SCOPE_OPTIONS) {
    const btn = el("button", {
      className: "todo-board__scope",
      type: "button",
      text: option.label,
      "aria-pressed": "false",
      onClick: () => {
        if (scope === option.value) return;
        scope = option.value;
        updateScopeButtons();
        renderBoard();
      },
    });
    scopeButtons[option.value] = btn;
    scopeGroup.append(btn);
  }

  function updateScopeButtons() {
    for (const option of SCOPE_OPTIONS) {
      const selected = scope === option.value;
      scopeButtons[option.value].classList.toggle("todo-board__scope--active", selected);
      scopeButtons[option.value].setAttribute("aria-pressed", selected ? "true" : "false");
    }
  }

  function updatePinButton() {
    pinBtn.title = pinned ? "Gỡ overlay" : "Ghim overlay";
    pinBtn.setAttribute("aria-label", pinBtn.title);
    pinBtn.classList.toggle("todo-board__icon-btn--active", pinned);
    queueMicrotask(() => window.lucide?.createIcons?.());
  }

  const toolbar = el("div", { className: "todo-board__toolbar" }, [
    el("form", { className: "todo-board__create" }, [
      titleInput,
      el("button", { className: "btn btn--primary", type: "submit", text: "Thêm" }),
    ]),
    el("div", { className: "todo-board__tools" }, [
      scopeGroup,
      iconButton({
        lucide: "layout-dashboard",
        title: "Dashboard",
        onClick: () => navigate(todoDashboardPath()),
      }),
      pinBtn,
    ]),
  ]);
  view.append(toolbar);

  const boardHost = el("div", { className: "todo-board__kanban-host" });
  view.append(boardHost);

  toolbar.querySelector("form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const title = titleInput.value.trim();
    if (!title) return;
    try {
      await createTodo({ title, notes: null });
      titleInput.value = "";
      showSuccess("Đã tạo todo");
      await reload();
    } catch (err) {
      showError(err.message);
    }
  });

  async function createInStatus(status) {
    const title = window.prompt(`Tiêu đề todo (${status})`);
    if (title == null) return;
    const trimmed = title.trim();
    if (!trimmed) return;
    try {
      const created = await createTodo({ title: trimmed, notes: null });
      if (status !== "todo") {
        const laneTodos = groupTodosByStatus(allTodos)[status] ?? [];
        const ordered = [created.id, ...laneTodos.map((todo) => todo.id)];
        await moveTodo(created.id, status, ordered);
      }
      showSuccess("Đã tạo todo");
      await reload();
    } catch (err) {
      showError(err.message);
    }
  }

  function expandLaneOrder(status, todoId, visibleOrderedIds) {
    // When scope/search hides cards, keep them in the lane order after the visible spine
    // so move_to_status does not drop their board_sort_order relative to the full lane.
    const othersInLane = allTodos
      .filter((todo) => todo.status === status && todo.id !== todoId)
      .sort(
        (a, b) =>
          Number(a.boardSortOrder) - Number(b.boardSortOrder) || Number(a.id) - Number(b.id),
      )
      .map((todo) => todo.id);
    const ordered = [...visibleOrderedIds];
    for (const id of othersInLane) {
      if (!ordered.includes(id)) ordered.push(id);
    }
    return ordered;
  }

  const handlers = {
    onMove: async (todoId, status, orderedTodoIds) => {
      try {
        const fullOrder = expandLaneOrder(status, todoId, orderedTodoIds);
        await moveTodo(todoId, status, fullOrder);
        await reload();
      } catch (err) {
        await reload();
        showError(err.message);
      }
    },
    onComplete: async (todo) => {
      try {
        await completeTodo(todo.id);
        await reload();
      } catch (err) {
        showError(err.message);
      }
    },
    onReopen: async (todo) => {
      try {
        await reopenTodo(todo.id);
        showSuccess("Todo đã được mở lại");
        await reload();
      } catch (err) {
        showError(err.message);
      }
    },
    onDelete: (todo) => {
      openConfirm({
        title: "Xóa todo?",
        message:
          `Xóa "${todo.title}"? Nếu todo đã có lịch sử, hệ thống sẽ ẩn todo ` +
          "nhưng vẫn giữ dữ liệu streak.",
        confirmLabel: "Xóa",
        onConfirm: async () => {
          try {
            await deleteTodo(todo.id);
            await reload();
          } catch (err) {
            showError(err.message);
          }
        },
      });
    },
    onEdit: (todo) => openEditModal(todo, reload),
    onCreateInStatus: createInStatus,
  };

  function renderBoard() {
    const searched = allTodos.filter((todo) => matchesTodoQuery(todo, query));
    const visible = filterTodosByScope(searched, scope, todayIso());
    groups = groupTodosByStatus(visible);
    clear(boardHost);
    boardHost.append(renderKanbanBoard({ groups, ...handlers }));
  }

  async function reload() {
    if (!isCurrent()) return;
    try {
      allTodos = await listKanbanTodos();
    } catch (err) {
      showError(err.message);
      return;
    }
    if (!isCurrent()) return;
    renderBoard();
  }

  async function refreshPin() {
    try {
      pinned = await getOverlayPinned();
      updatePinButton();
    } catch (err) {
      showError(err.message);
    }
  }

  updateScopeButtons();
  await refreshPin();
  await reload();
}
