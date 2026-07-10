import { el } from "../core/dom.js";
import { formatDateShort } from "../core/format.js";
import { KANBAN_STATUSES } from "./todo-kanban-state.js";

const LANE_TITLES = {
  backlog: "Backlog",
  todo: "Cần làm",
  in_progress: "Đang làm",
  done: "Xong",
};

const PRIORITY_LABELS = {
  high: "Cao",
  medium: "Trung bình",
  low: "Thấp",
};

function iconEl(name) {
  return el("i", { "data-lucide": name, "aria-hidden": "true" });
}

function iconButton({ lucide, title, onClick, className = "" }) {
  return el(
    "button",
    {
      className: `btn btn--ghost btn--icon todo-kanban__icon-btn${className ? ` ${className}` : ""}`,
      type: "button",
      title,
      "aria-label": title,
      onClick,
    },
    [iconEl(lucide)],
  );
}

function dropIndex(event, list) {
  const cards = [...list.querySelectorAll("[data-todo-id]:not(.todo-kanban__card--dragging)")];
  if (cards.length === 0) return 0;
  const y = event.clientY;
  for (let i = 0; i < cards.length; i += 1) {
    const rect = cards[i].getBoundingClientRect();
    if (y < rect.top + rect.height / 2) return i;
  }
  return cards.length;
}

function notePreview(notes) {
  const text = String(notes ?? "").trim().replace(/\s+/g, " ");
  if (!text) return null;
  return text.length > 80 ? `${text.slice(0, 80)}…` : text;
}

function renderCard(todo, { onComplete, onReopen, onEdit, onDelete }) {
  const priority = PRIORITY_LABELS[todo.priority] ? todo.priority : "medium";
  const isDone = todo.status === "done";
  const card = el("article", {
    className: `todo-kanban__card todo-kanban__card--priority-${priority}${isDone ? " todo-kanban__card--done" : ""}`,
    "data-todo-id": String(todo.id),
    draggable: "true",
  });

  const actions = [];
  if (isDone && typeof onReopen === "function") {
    actions.push(
      iconButton({
        lucide: "rotate-ccw",
        title: "Mở lại",
        onClick: (event) => {
          event.stopPropagation();
          onReopen(todo);
        },
      }),
    );
  } else if (!isDone && typeof onComplete === "function") {
    actions.push(
      iconButton({
        lucide: "check",
        title: "Hoàn thành",
        onClick: (event) => {
          event.stopPropagation();
          onComplete(todo);
        },
      }),
    );
  }
  if (typeof onEdit === "function") {
    actions.push(
      iconButton({
        lucide: "pencil",
        title: "Sửa",
        onClick: (event) => {
          event.stopPropagation();
          onEdit(todo);
        },
      }),
    );
  }
  if (typeof onDelete === "function") {
    actions.push(
      iconButton({
        lucide: "trash-2",
        title: "Xóa",
        className: "todo-kanban__icon-btn--danger",
        onClick: (event) => {
          event.stopPropagation();
          onDelete(todo);
        },
      }),
    );
  }

  const metaChildren = [
    el("span", {
      className: `todo-kanban__priority todo-kanban__priority--${priority}`,
      text: PRIORITY_LABELS[priority] ?? priority,
    }),
  ];
  if (todo.scheduleDate) {
    metaChildren.push(
      el("span", {
        className: "todo-kanban__schedule",
        text: formatDateShort(todo.scheduleDate),
        title: todo.scheduleDate,
      }),
    );
  }

  const preview = notePreview(todo.notes);
  card.append(
    el("div", { className: "todo-kanban__card-head" }, [
      el("h3", { className: "todo-kanban__card-title", text: todo.title ?? "" }),
      el("div", { className: "todo-kanban__card-actions" }, actions),
    ]),
    el("div", { className: "todo-kanban__card-meta" }, metaChildren),
  );
  if (preview) {
    card.append(el("p", { className: "todo-kanban__card-notes", text: preview }));
  }

  card.addEventListener("dragstart", (event) => {
    card.classList.add("todo-kanban__card--dragging");
    event.dataTransfer.setData("text/todo-id", String(todo.id));
    event.dataTransfer.effectAllowed = "move";
  });
  card.addEventListener("dragend", () => {
    card.classList.remove("todo-kanban__card--dragging");
  });

  return card;
}

function renderLane(status, todos, handlers) {
  const { onMove, onComplete, onReopen, onEdit, onDelete, onCreateInStatus } = handlers;
  const list = el("div", {
    className: "todo-kanban__list",
    role: "list",
  });

  if (todos.length === 0) {
    list.append(
      el("p", {
        className: "todo-kanban__empty",
        text: "Chưa có việc trong cột này",
      }),
    );
  } else {
    for (const todo of todos) {
      list.append(renderCard(todo, { onComplete, onReopen, onEdit, onDelete }));
    }
  }

  const lane = el("section", {
    className: "todo-kanban__lane",
    "data-status": status,
  });

  const head = el("header", { className: "todo-kanban__lane-head" }, [
    el("div", { className: "todo-kanban__lane-title-wrap" }, [
      el("span", {
        className: `todo-kanban__status-dot todo-kanban__status-dot--${status}`,
        "aria-hidden": "true",
      }),
      el("h2", {
        className: "todo-kanban__lane-title",
        text: LANE_TITLES[status] ?? status,
      }),
      el("span", {
        className: "todo-kanban__lane-count",
        text: String(todos.length),
      }),
    ]),
    iconButton({
      lucide: "plus",
      title: `Thêm vào ${LANE_TITLES[status] ?? status}`,
      onClick: () => onCreateInStatus?.(status),
    }),
  ]);

  const saving = el("div", {
    className: "todo-kanban__lane-saving",
    hidden: "true",
    text: "Đang lưu…",
  });

  lane.append(head, saving, list);

  let dragDepth = 0;

  lane.addEventListener("dragenter", (event) => {
    event.preventDefault();
    dragDepth += 1;
    lane.classList.add("todo-kanban__lane--dragover");
  });
  lane.addEventListener("dragleave", () => {
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) lane.classList.remove("todo-kanban__lane--dragover");
  });
  lane.addEventListener("dragover", (event) => {
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
  });
  lane.addEventListener("drop", async (event) => {
    event.preventDefault();
    dragDepth = 0;
    lane.classList.remove("todo-kanban__lane--dragover");
    const todoId = Number(event.dataTransfer.getData("text/todo-id"));
    if (!Number.isFinite(todoId) || todoId <= 0 || typeof onMove !== "function") return;

    const orderedTodoIds = [...list.querySelectorAll("[data-todo-id]")]
      .map((node) => Number(node.dataset.todoId))
      .filter((id) => id !== todoId);
    orderedTodoIds.splice(dropIndex(event, list), 0, todoId);

    lane.classList.add("todo-kanban__lane--saving");
    saving.removeAttribute("hidden");
    try {
      await onMove(todoId, status, orderedTodoIds);
    } finally {
      lane.classList.remove("todo-kanban__lane--saving");
      saving.setAttribute("hidden", "true");
    }
  });

  return lane;
}

/**
 * @param {{
 *   groups: Record<string, object[]>,
 *   onMove?: (todoId: number, status: string, orderedTodoIds: number[]) => Promise<void> | void,
 *   onComplete?: (todo: object) => void,
 *   onReopen?: (todo: object) => void,
 *   onEdit?: (todo: object) => void,
 *   onDelete?: (todo: object) => void,
 *   onCreateInStatus?: (status: string) => void,
 * }} options
 */
export function renderKanbanBoard({
  groups,
  onMove,
  onComplete,
  onReopen,
  onEdit,
  onDelete,
  onCreateInStatus,
}) {
  let activeStatus = "todo";
  const board = el("div", { className: "todo-kanban" });
  const tabs = el("div", {
    className: "todo-kanban__tabs",
    role: "tablist",
    "aria-label": "Cột Kanban",
  });
  const lanesWrap = el("div", { className: "todo-kanban__board" });
  const handlers = { onMove, onComplete, onReopen, onEdit, onDelete, onCreateInStatus };
  const lanes = [];

  for (const status of KANBAN_STATUSES) {
    const todos = groups?.[status] ?? [];
    const lane = renderLane(status, todos, handlers);
    lanes.push(lane);
    lanesWrap.append(lane);

    const tab = el("button", {
      className: "todo-kanban__tab",
      type: "button",
      role: "tab",
      "data-status": status,
      "aria-selected": "false",
      onClick: () => setActiveStatus(status),
    }, [
      el("span", {
        className: `todo-kanban__status-dot todo-kanban__status-dot--${status}`,
        "aria-hidden": "true",
      }),
      el("span", { className: "todo-kanban__tab-label", text: LANE_TITLES[status] ?? status }),
      el("span", { className: "todo-kanban__tab-count", text: String(todos.length) }),
    ]);
    tabs.append(tab);
  }

  function setActiveStatus(status) {
    activeStatus = status;
    for (const lane of lanes) {
      lane.classList.toggle("todo-kanban__lane--active", lane.dataset.status === status);
    }
    for (const tab of tabs.querySelectorAll(".todo-kanban__tab")) {
      const selected = tab.dataset.status === status;
      tab.classList.toggle("todo-kanban__tab--active", selected);
      tab.setAttribute("aria-selected", selected ? "true" : "false");
    }
  }

  board.append(tabs, lanesWrap);
  setActiveStatus(activeStatus);

  queueMicrotask(() => {
    window.lucide?.createIcons?.();
  });

  return board;
}
