import { el, clear } from "../core/dom.js";
import { todoDashboardPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { openModal, closeModal } from "../components/modal.js";
import { openConfirm } from "../components/confirm-dialog.js";
import { renderTopbar } from "../components/topbar.js";
import { showError, showSuccess } from "../components/toast.js";
import { createDateInput } from "../components/date-input.js";
import { createDurationInput } from "../components/duration-input.js";
import {
  DEFAULT_REMINDER_TIME,
  isValidReminderTime,
  normalizeReminderTime,
} from "../components/reminder-time.js";
import { renderKanbanBoard } from "../components/todo-kanban.js";
import {
  boardStatusesForScope,
  filterTodosByScope,
  groupTodosByStatus,
  matchesTodoQuery,
  unpackTodoBoardSnapshot,
  unpackTodoCompletionReport,
} from "../components/todo-kanban-state.js";
import {
  renderCompletionReportError,
  renderTodoCompletionHeatmap,
  renderWeekCompletionSummary,
} from "../components/todo-completion-summary.js";
import {
  completeTodo,
  createTodo,
  deleteTodo,
  getOverlayPinned,
  getTodoCompletionReport,
  listKanbanTodos,
  moveTodo,
  setOverlayPinned,
  updateTodo,
} from "../services/todos.js";
import {
  clearLocalBoardRequestId,
  rememberLocalBoardRequestId,
  setTodoBoardSoftRefresh,
} from "../todo-refresh-state.js";

function newBoardRequestId() {
  return crypto.randomUUID();
}

const SCOPE_OPTIONS = [
  { value: "today", label: "Hôm nay" },
  { value: "week", label: "Tuần này" },
  { value: "all", label: "Tất cả" },
];

const PRIORITY_VALUES = ["high", "medium", "low"];
const STATUS_LABELS = { todo: "Cần làm", in_progress: "Đang làm", done: "Xong" };

/** Matches Rust `validate_todo_reminder` when schedule is missing. */
export const TODO_UNSCHEDULED_REMINDER_HINT =
  "Todo chưa có ngày xếp lịch không thể bật nhắc";

/** Survives real remounts (route leave/return). Soft refresh keeps live scope. */
let persistedBoardScope = "all";

export function resolveBoardScope(value) {
  return SCOPE_OPTIONS.some((option) => option.value === value) ? value : "all";
}

/** Reminder controls require a non-empty schedule date. */
export function isTodoReminderAvailable(scheduleDate) {
  return typeof scheduleDate === "string" && scheduleDate.trim() !== "";
}

/**
 * Defaults for create (`todo` null/undefined) or edit from Todo response.
 * @param {{ reminderEnabled?: boolean, reminderTime?: string | null } | null | undefined} todo
 */
export function resolveTodoReminderDefaults(todo) {
  if (!todo) {
    return { enabled: true, time: DEFAULT_REMINDER_TIME };
  }
  const enabled = todo.reminderEnabled === true;
  const normalized = normalizeReminderTime(todo.reminderTime);
  const time = isValidReminderTime(normalized) ? normalized : DEFAULT_REMINDER_TIME;
  return { enabled, time };
}

/**
 * Build update payload: title/notes/priority always; schedule/reminder only when changed.
 * When unscheduled, reminder fields are never sent (setting stays; occurrence suppressed server-side).
 */
export function buildTodoUpdatePayload({
  title,
  notes,
  priority,
  nextSchedule,
  initialSchedule,
  reminderEnabled,
  reminderTime,
  initialReminderEnabled,
  initialReminderTime,
}) {
  const payload = { title, notes, priority };
  if (nextSchedule !== initialSchedule) {
    payload.scheduleDate = nextSchedule;
  }

  const scheduled = isTodoReminderAvailable(nextSchedule);
  if (!scheduled) return payload;

  const time = normalizeReminderTime(reminderTime);
  if (reminderEnabled !== initialReminderEnabled) {
    payload.reminderEnabled = reminderEnabled;
  }
  if (time !== initialReminderTime) {
    payload.reminderTime = time;
  }
  return payload;
}

export function buildTodoCreatePayload({
  title,
  priority = "medium",
  status = null,
  reminderEnabled,
  reminderTime,
  estimatedDurationMinutes = null,
}) {
  const payload = {
    title,
    notes: null,
    priority,
    estimatedDurationMinutes,
  };
  if (status) payload.status = status;
  if (reminderEnabled !== undefined) payload.reminderEnabled = reminderEnabled;
  if (reminderTime !== undefined) payload.reminderTime = reminderTime;
  return payload;
}

function syncPrioritySelectClass(selectEl) {
  const value = PRIORITY_VALUES.includes(selectEl.value) ? selectEl.value : "medium";
  for (const p of PRIORITY_VALUES) {
    selectEl.classList.toggle(`todo-board__priority--${p}`, p === value);
  }
}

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

/**
 * Reminder checkbox + time controls (Goal-like UX, with Todo schedule gating).
 * @param {{ enabled: boolean, time: string, idPrefix: string, available: boolean }} opts
 */
function createReminderControls({ enabled, time, idPrefix, available }) {
  const reminderEnabledInput = el("input", {
    type: "checkbox",
    className: "reminder-field__checkbox",
    id: `${idPrefix}-reminder-enabled`,
  });
  reminderEnabledInput.checked = enabled;

  const reminderTimeInput = el("input", {
    className: "input",
    id: `${idPrefix}-reminder-time`,
    type: "time",
    step: "60",
  });
  reminderTimeInput.value = time;

  const reminderTimeField = el("div", { className: "field" }, [
    el("label", { className: "field__label", htmlFor: `${idPrefix}-reminder-time`, text: "Giờ nhắc" }),
    reminderTimeInput,
    el("span", { className: "field__error", text: "" }),
  ]);

  const hintEl = el("span", {
    className: "reminder-field__hint",
    text: TODO_UNSCHEDULED_REMINDER_HINT,
  });

  const reminderEnabledRow = el("label", { className: "reminder-field__toggle" }, [
    reminderEnabledInput,
    el("span", { text: "Bật nhắc nhở" }),
  ]);

  const block = el("div", { className: "reminder-field" }, [
    reminderEnabledRow,
    hintEl,
    reminderTimeField,
  ]);

  const syncTimeVisibility = () => {
    const on = reminderEnabledInput.checked && !reminderEnabledInput.disabled;
    reminderTimeField.hidden = !on;
    if (!on) {
      const err = reminderTimeField.querySelector(".field__error");
      if (err) err.textContent = "";
      reminderTimeInput.classList.remove("input--error");
    }
  };

  const setAvailable = (nextAvailable) => {
    reminderEnabledInput.disabled = !nextAvailable;
    reminderTimeInput.disabled = !nextAvailable;
    block.classList.toggle("reminder-field--unavailable", !nextAvailable);
    hintEl.hidden = nextAvailable;
    if (!nextAvailable) {
      // Keep saved enabled/time values; only gate interaction.
      reminderTimeField.hidden = false;
      const err = reminderTimeField.querySelector(".field__error");
      if (err) err.textContent = "";
      reminderTimeInput.classList.remove("input--error");
    } else {
      syncTimeVisibility();
    }
  };

  reminderEnabledInput.addEventListener("change", syncTimeVisibility);
  setAvailable(available);

  return {
    block,
    reminderEnabledInput,
    reminderTimeInput,
    reminderTimeField,
    setAvailable,
    readValues() {
      return {
        reminderEnabled: reminderEnabledInput.checked,
        reminderTime: normalizeReminderTime(reminderTimeInput.value),
      };
    },
    validate() {
      if (reminderEnabledInput.disabled || !reminderEnabledInput.checked) {
        const err = reminderTimeField.querySelector(".field__error");
        if (err) err.textContent = "";
        reminderTimeInput.classList.remove("input--error");
        return true;
      }
      const timeValue = normalizeReminderTime(reminderTimeInput.value);
      const err = reminderTimeField.querySelector(".field__error");
      if (!isValidReminderTime(timeValue)) {
        if (err) err.textContent = "Giờ nhắc không hợp lệ";
        reminderTimeInput.classList.add("input--error");
        return false;
      }
      if (err) err.textContent = "";
      reminderTimeInput.classList.remove("input--error");
      reminderTimeInput.value = timeValue;
      return true;
    },
  };
}

function readScheduleIso(scheduleInput) {
  const raw = scheduleInput.value.trim();
  if (!raw) return { ok: true, value: null };
  const iso = scheduleInput.getIsoValue();
  if (!iso) return { ok: false, value: null };
  return { ok: true, value: iso };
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

  const priorityInput = el("select", { className: "input todo-board__priority" }, [
    el("option", { value: "high", text: "Cao" }),
    el("option", { value: "medium", text: "Trung bình" }),
    el("option", { value: "low", text: "Thấp" }),
  ]);
  const currentPriority = PRIORITY_VALUES.includes(todo.priority)
    ? todo.priority
    : "medium";
  priorityInput.value = currentPriority;
  syncPrioritySelectClass(priorityInput);
  priorityInput.addEventListener("change", () => syncPrioritySelectClass(priorityInput));

  const scheduleInput = createDateInput({
    valueIso: todo.scheduleDate ?? "",
    placeholder: "DD/MM/YYYY (tuỳ chọn)",
  });
  const initialSchedule = todo.scheduleDate ?? null;
  const { enabled: initialReminderEnabled, time: initialReminderTime } =
    resolveTodoReminderDefaults(todo);

  const reminder = createReminderControls({
    enabled: initialReminderEnabled,
    time: initialReminderTime,
    idPrefix: `todo-edit-${todo.id}`,
    available: isTodoReminderAvailable(initialSchedule),
  });

  const syncReminderFromSchedule = () => {
    const raw = scheduleInput.value.trim();
    if (!raw) {
      reminder.setAvailable(false);
      return;
    }
    const iso = scheduleInput.getIsoValue();
    reminder.setAvailable(Boolean(iso));
  };
  scheduleInput.addEventListener("input", syncReminderFromSchedule);
  scheduleInput.addEventListener("change", syncReminderFromSchedule);
  scheduleInput.addEventListener("blur", syncReminderFromSchedule);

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
    reminder.block,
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
          const schedule = readScheduleIso(scheduleInput);
          if (!schedule.ok) {
            showError("Ngày lịch không hợp lệ (DD/MM/YYYY)");
            return;
          }
          if (!reminder.validate()) return;
          const { reminderEnabled, reminderTime } = reminder.readValues();
          try {
            const payload = buildTodoUpdatePayload({
              title: titleInput.value.trim(),
              notes: notesInput.value.trim(),
              priority: priorityInput.value,
              nextSchedule: schedule.value,
              initialSchedule,
              reminderEnabled,
              reminderTime,
              initialReminderEnabled,
              initialReminderTime,
            });
            const requestId = newBoardRequestId();
            rememberLocalBoardRequestId(requestId);
            let snapshot;
            try {
              snapshot = unpackTodoBoardSnapshot(await updateTodo(todo.id, payload, requestId));
            } catch (err) {
              clearLocalBoardRequestId(requestId);
              throw err;
            }
            closeModal();
            showSuccess("Đã cập nhật todo");
            await onSaved(snapshot);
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

export function completionPresentationForScope(scope, report) {
  if (scope === "today") return { kind: "none" };
  if (scope === "week") return { kind: "week", completedThisWeek: report?.completedThisWeek ?? 0 };
  return { kind: "heatmap", report };
}

export async function mountTodoBoardView(container, headerEl, isCurrent) {
  let query = "";
  let scope = resolveBoardScope(persistedBoardScope);
  let allTodos = [];
  let boardToday = null;
  let groups = groupTodosByStatus([]);
  let pinned = false;
  let completionReport = null;
  let completionReportError = null;
  let optionsOpen = false;

  const titleInput = el("input", {
    className: "input todo-board__title-input",
    type: "text",
    placeholder: "Thêm todo mới...",
  });
  const priorityInput = el("select", {
    className: "input todo-board__priority",
    "aria-label": "Độ ưu tiên",
  }, [
    el("option", { value: "high", text: "Cao" }),
    el("option", { value: "medium", text: "Trung bình" }),
    el("option", { value: "low", text: "Thấp" }),
  ]);
  priorityInput.value = "medium";
  syncPrioritySelectClass(priorityInput);
  priorityInput.addEventListener("change", () => syncPrioritySelectClass(priorityInput));
  const createDuration = createDurationInput({ idPrefix: "todo-create-duration" });

  // Create always schedules for today — reminder controls stay available.
  const createReminderDefaults = resolveTodoReminderDefaults(null);
  const createReminder = createReminderControls({
    enabled: createReminderDefaults.enabled,
    time: createReminderDefaults.time,
    idPrefix: "todo-create",
    available: true,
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

  const dashboardBtn = iconButton({
    lucide: "layout-dashboard",
    title: "Dashboard",
    onClick: () => navigate(todoDashboardPath()),
  });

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
      actions: [dashboardBtn, pinBtn],
    }),
  );

  clear(container);
  const view = el("div", { className: "view todo-board" });
  container.append(view);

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
        persistedBoardScope = scope;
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

  function isCreateOptionsCustomized() {
    const hasDuration = Boolean(createDuration.amountInput.value.trim());
    const { reminderEnabled, reminderTime } = createReminder.readValues();
    return (
      hasDuration ||
      reminderEnabled !== true ||
      reminderTime !== DEFAULT_REMINDER_TIME
    );
  }

  function updateOptionsButton() {
    const active = isCreateOptionsCustomized();
    optionsBtn.classList.toggle("todo-board__options-btn--active", active);
    optionsBtn.setAttribute("aria-expanded", optionsOpen ? "true" : "false");
    optionsPopover.hidden = !optionsOpen;
    queueMicrotask(() => window.lucide?.createIcons?.());
  }

  function setOptionsOpen(next) {
    optionsOpen = next;
    updateOptionsButton();
    if (optionsOpen) {
      document.addEventListener("pointerdown", onDocPointerDown);
      document.addEventListener("keydown", onDocKeyDown);
    } else {
      detachDocListeners();
    }
  }

  const optionsPopover = el("div", {
    className: "todo-board__options-popover",
    hidden: "true",
    role: "dialog",
    "aria-label": "Tuỳ chọn tạo todo",
  }, [
    createDuration.block,
    createReminder.block,
  ]);

  const optionsBtn = iconButton({
    lucide: "sliders-horizontal",
    title: "Tuỳ chọn",
    className: "todo-board__options-btn",
    onClick: (event) => {
      event.preventDefault();
      event.stopPropagation();
      setOptionsOpen(!optionsOpen);
    },
  });

  const createForm = el("form", { className: "todo-board__create" }, [
    el("div", { className: "todo-board__create-main" }, [
      titleInput,
      priorityInput,
      optionsBtn,
      el("button", { className: "btn btn--primary", type: "submit", text: "Thêm" }),
    ]),
    optionsPopover,
  ]);

  const controlRow = el("div", { className: "todo-board__controls" }, [scopeGroup]);
  view.append(createForm, controlRow);

  const summaryHost = el("div", { className: "todo-board__completion-host" });
  const boardHost = el("div", { className: "todo-board__kanban-host" });
  view.append(summaryHost, boardHost);

  function detachDocListeners() {
    document.removeEventListener("pointerdown", onDocPointerDown);
    document.removeEventListener("keydown", onDocKeyDown);
  }

  const onDocPointerDown = (event) => {
    if (!isCurrent()) {
      detachDocListeners();
      return;
    }
    if (!optionsOpen) return;
    if (createForm.contains(event.target)) return;
    setOptionsOpen(false);
  };
  const onDocKeyDown = (event) => {
    if (!isCurrent()) {
      detachDocListeners();
      return;
    }
    if (event.key === "Escape" && optionsOpen) setOptionsOpen(false);
  };
  createDuration.amountInput.addEventListener("input", updateOptionsButton);
  createDuration.unitInput.addEventListener("change", updateOptionsButton);
  createReminder.reminderEnabledInput.addEventListener("change", updateOptionsButton);
  createReminder.reminderTimeInput.addEventListener("input", updateOptionsButton);
  createReminder.reminderTimeInput.addEventListener("change", updateOptionsButton);
  updateOptionsButton();

  function applySnapshot(snapshot) {
    const unpacked =
      snapshot && typeof snapshot.today === "string" && Array.isArray(snapshot.todos)
        ? snapshot
        : unpackTodoBoardSnapshot(snapshot);
    allTodos = unpacked.todos;
    boardToday = unpacked.today;
    renderBoard();
  }

  async function applyLocalMutate(invokeWithRequestId) {
    const requestId = newBoardRequestId();
    rememberLocalBoardRequestId(requestId);
    try {
      const snapshot = unpackTodoBoardSnapshot(await invokeWithRequestId(requestId));
      applySnapshot(snapshot);
      return snapshot;
    } catch (err) {
      clearLocalBoardRequestId(requestId);
      throw err;
    }
  }

  createForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    const title = titleInput.value.trim();
    if (!title) return;
    if (!createDuration.validate()) {
      setOptionsOpen(true);
      return;
    }
    if (!createReminder.validate()) {
      setOptionsOpen(true);
      return;
    }
    const { reminderEnabled, reminderTime } = createReminder.readValues();
    try {
      await applyLocalMutate((requestId) =>
        createTodo(
          buildTodoCreatePayload({
            title,
            priority: priorityInput.value,
            reminderEnabled,
            reminderTime,
            estimatedDurationMinutes: createDuration.readMinutes(),
          }),
          requestId,
        ),
      );
      titleInput.value = "";
      priorityInput.value = "medium";
      createDuration.reset();
      syncPrioritySelectClass(priorityInput);
      createReminder.reminderEnabledInput.checked = true;
      createReminder.reminderTimeInput.value = DEFAULT_REMINDER_TIME;
      createReminder.setAvailable(true);
      setOptionsOpen(false);
      updateOptionsButton();
      showSuccess("Đã tạo todo");
    } catch (err) {
      showError(err.message);
    }
  });

  async function createInStatus(status) {
    const titleInput = el("input", {
      className: "input",
      type: "text",
      placeholder: "Tiêu đề todo...",
    });
    const duration = createDurationInput({
      idPrefix: `todo-create-${status}-duration`,
    });
    const form = el("div", { className: "todo-create-status-form" }, [
      el("label", { className: "field" }, [
        el("span", { className: "field__label", text: "Tiêu đề" }),
        titleInput,
      ]),
      duration.block,
      el("div", { className: "modal__actions" }, [
        el("button", {
          className: "btn btn--ghost",
          type: "button",
          text: "Hủy",
          onClick: () => closeModal(),
        }),
        el("button", {
          className: "btn btn--primary",
          type: "button",
          text: "Thêm",
          onClick: async () => {
            const title = titleInput.value.trim();
            if (!title) {
              titleInput.classList.add("input--error");
              return;
            }
            titleInput.classList.remove("input--error");
            if (!duration.validate()) return;
            try {
              await applyLocalMutate((requestId) =>
                createTodo(
                  buildTodoCreatePayload({
                    title,
                    status,
                    estimatedDurationMinutes: duration.readMinutes(),
                  }),
                  requestId,
                ),
              );
              closeModal();
              showSuccess("Đã tạo todo");
            } catch (err) {
              showError(err.message);
            }
          },
        }),
      ]),
    ]);
    openModal(`Thêm vào ${STATUS_LABELS[status] ?? status}`, form);
    titleInput.focus();
  }

  const handlers = {
    onMove: async (todoId, status, orderedTodoIds) => {
      try {
        // Visible spine only — backend merges hidden (Option B).
        await applyLocalMutate((requestId) =>
          moveTodo(todoId, status, orderedTodoIds, requestId),
        );
      } catch (err) {
        await softRefresh();
        showError(err.message);
      }
    },
    onComplete: async (todo) => {
      try {
        await applyLocalMutate((requestId) => completeTodo(todo.id, requestId));
      } catch (err) {
        showError(err.message);
      }
    },
    onDelete: (todo) => {
      const isDone = todo.status === "done";
      const message = isDone
        ? `Xóa "${todo.title}"? Lượt hoàn thành sẽ bị loại khỏi thống kê và heatmap.`
        : `Xóa "${todo.title}"?`;
      openConfirm({
        title: "Xóa todo?",
        message,
        confirmLabel: "Xóa",
        onConfirm: async () => {
          try {
            await applyLocalMutate((requestId) => deleteTodo(todo.id, requestId));
          } catch (err) {
            showError(err.message);
          }
        },
      });
    },
    onEdit: (todo) => openEditModal(todo, applySnapshot),
    onCreateInStatus: createInStatus,
  };

  function renderBoard() {
    if (boardToday == null) return;
    const searched = allTodos.filter((todo) => matchesTodoQuery(todo, query));
    const visible = filterTodosByScope(searched, scope, boardToday);
    groups = groupTodosByStatus(visible);
    clear(summaryHost);
    if (scope !== "today") {
      if (completionReportError || !completionReport) {
        summaryHost.append(
          renderCompletionReportError(async () => {
            await reloadCompletionReport();
            if (isCurrent()) renderBoard();
          }),
        );
      } else if (scope === "week") {
        summaryHost.append(renderWeekCompletionSummary(completionReport.completedThisWeek));
      } else {
        summaryHost.append(renderTodoCompletionHeatmap(completionReport));
      }
    }
    clear(boardHost);
    boardHost.append(
      renderKanbanBoard({ groups, statuses: boardStatusesForScope(scope), ...handlers }),
    );
  }

  async function reloadCompletionReport() {
    try {
      completionReport = unpackTodoCompletionReport(await getTodoCompletionReport());
      completionReportError = null;
    } catch (err) {
      completionReport = null;
      completionReportError = err;
    }
  }

  /** Soft-refresh / initial load: list + applySnapshot + reload completion report. */
  async function softRefresh() {
    if (!isCurrent()) return;
    try {
      const snapshot = unpackTodoBoardSnapshot(await listKanbanTodos());
      if (!isCurrent()) return;
      applySnapshot(snapshot);
    } catch (err) {
      showError(err.message);
      return;
    }
    await reloadCompletionReport();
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

  setTodoBoardSoftRefresh(() => softRefresh());
  updateScopeButtons();
  await refreshPin();
  await softRefresh();
}
