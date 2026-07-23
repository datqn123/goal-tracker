import { el } from "../core/dom.js";
import { formatDateShort } from "../core/format.js";
import { KANBAN_STATUSES, todoCardCapabilities } from "./todo-kanban-state.js";

const LANE_TITLES = {
  todo: "Cần làm",
  in_progress: "Đang làm",
  done: "Xong",
};

const PRIORITY_LABELS = {
  high: "Cao",
  medium: "Trung bình",
  low: "Thấp",
};

/** HTML5 DnD is unreliable in Tauri WebView2 (forbidden cursor). Use pointer drag. */
const DRAG_THRESHOLD_PX = 6;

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

function dropIndexAtY(list, clientY, draggingTodoId) {
  const cards = [...list.querySelectorAll("[data-todo-id]")].filter(
    (node) => Number(node.dataset.todoId) !== draggingTodoId,
  );
  if (cards.length === 0) return 0;
  for (let i = 0; i < cards.length; i += 1) {
    const rect = cards[i].getBoundingClientRect();
    if (clientY < rect.top + rect.height / 2) return i;
  }
  return cards.length;
}

function notePreview(notes) {
  const text = String(notes ?? "").trim().replace(/\s+/g, " ");
  if (!text) return null;
  return text.length > 80 ? `${text.slice(0, 80)}…` : text;
}

function renderCard(todo, { onComplete, onEdit, onDelete }) {
  const caps = todoCardCapabilities(todo);
  const priority = PRIORITY_LABELS[todo.priority] ? todo.priority : "medium";
  const isDone = todo.status === "done";
  const card = el("article", {
    className: `todo-kanban__card todo-kanban__card--priority-${priority}${isDone ? " todo-kanban__card--done" : ""}`,
    "data-todo-id": String(todo.id),
    "data-todo-status": todo.status,
    "data-drag-disabled": caps.canDrag ? "false" : "true",
  });

  const actions = [];
  if (caps.canComplete && typeof onComplete === "function") {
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
  if (caps.canEdit && typeof onEdit === "function") {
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

  return card;
}

function renderLane(status, todos, handlers) {
  const { onComplete, onEdit, onDelete, onCreateInStatus } = handlers;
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
      list.append(renderCard(todo, { onComplete, onEdit, onDelete }));
    }
  }

  const lane = el("section", {
    className: "todo-kanban__lane",
    "data-status": status,
  });

  const titleWrap = el("div", { className: "todo-kanban__lane-title-wrap" }, [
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
  ]);

  const head = el("header", { className: "todo-kanban__lane-head" }, [titleWrap]);
  if (status !== "done") {
    head.append(
      iconButton({
        lucide: "plus",
        title: `Thêm vào ${LANE_TITLES[status] ?? status}`,
        onClick: () => onCreateInStatus?.(status),
      }),
    );
  }

  const saving = el("div", {
    className: "todo-kanban__lane-saving",
    hidden: "true",
    text: "Đang lưu…",
  });

  lane.append(head, saving, list);
  return lane;
}

function attachPointerDrag(board, onMove) {
  let session = null;

  function clearLaneHighlight() {
    for (const lane of board.querySelectorAll(".todo-kanban__lane--dragover")) {
      lane.classList.remove("todo-kanban__lane--dragover");
    }
  }

  function laneFromPoint(clientX, clientY) {
    const stack = document.elementsFromPoint(clientX, clientY);
    for (const node of stack) {
      if (!(node instanceof Element)) continue;
      const lane = node.closest?.(".todo-kanban__lane");
      if (lane && board.contains(lane)) return lane;
    }
    return null;
  }

  function updateHighlight(clientX, clientY) {
    clearLaneHighlight();
    const lane = laneFromPoint(clientX, clientY);
    if (lane) lane.classList.add("todo-kanban__lane--dragover");
    return lane;
  }

  function cleanupGhost() {
    session?.ghost?.remove();
    if (session?.card) session.card.classList.remove("todo-kanban__card--dragging");
  }

  function endSession() {
    clearLaneHighlight();
    cleanupGhost();
    if (session?.pointerId != null && session.card?.hasPointerCapture?.(session.pointerId)) {
      try {
        session.card.releasePointerCapture(session.pointerId);
      } catch {
        /* ignore */
      }
    }
    session = null;
  }

  async function commitDrop(clientX, clientY) {
    if (!session?.active || typeof onMove !== "function") {
      endSession();
      return;
    }
    const todoId = session.todoId;
    const lane = laneFromPoint(clientX, clientY);
    endSession();
    if (!lane) return;

    const status = lane.dataset.status;
    const list = lane.querySelector(".todo-kanban__list");
    const saving = lane.querySelector(".todo-kanban__lane-saving");
    if (!status || !list) return;

    const orderedTodoIds = [...list.querySelectorAll("[data-todo-id]")]
      .map((node) => Number(node.dataset.todoId))
      .filter((id) => id !== todoId);
    orderedTodoIds.splice(dropIndexAtY(list, clientY, todoId), 0, todoId);

    lane.classList.add("todo-kanban__lane--saving");
    saving?.removeAttribute("hidden");
    try {
      await onMove(todoId, status, orderedTodoIds);
    } finally {
      lane.classList.remove("todo-kanban__lane--saving");
      saving?.setAttribute("hidden", "true");
    }
  }

  board.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    if (event.target.closest("button, a, input, textarea, select")) return;
    const card = event.target.closest(".todo-kanban__card");
    if (!card || !board.contains(card)) return;
    if (card.dataset.dragDisabled === "true") return;

    const todoId = Number(card.dataset.todoId);
    if (!Number.isFinite(todoId) || todoId <= 0) return;

    session = {
      pointerId: event.pointerId,
      todoId,
      card,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
      ghost: null,
    };
  });

  board.addEventListener("pointermove", (event) => {
    if (!session || event.pointerId !== session.pointerId) return;
    const dx = event.clientX - session.startX;
    const dy = event.clientY - session.startY;
    if (!session.active) {
      if (dx * dx + dy * dy < DRAG_THRESHOLD_PX ** 2) return;
      session.active = true;
      session.card.classList.add("todo-kanban__card--dragging");
      try {
        session.card.setPointerCapture(event.pointerId);
      } catch {
        /* ignore */
      }
      const ghost = session.card.cloneNode(true);
      ghost.classList.add("todo-kanban__card--ghost");
      ghost.querySelectorAll("button").forEach((btn) => btn.remove());
      ghost.style.width = `${session.card.getBoundingClientRect().width}px`;
      document.body.append(ghost);
      session.ghost = ghost;
    }

    if (session.ghost) {
      session.ghost.style.transform = `translate(${event.clientX + 12}px, ${event.clientY + 12}px)`;
    }
    updateHighlight(event.clientX, event.clientY);
  });

  board.addEventListener("pointerup", (event) => {
    if (!session || event.pointerId !== session.pointerId) return;
    if (!session.active) {
      endSession();
      return;
    }
    commitDrop(event.clientX, event.clientY);
  });

  board.addEventListener("pointercancel", (event) => {
    if (!session || event.pointerId !== session.pointerId) return;
    endSession();
  });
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
  statuses = KANBAN_STATUSES,
  onMove,
  onComplete,
  onEdit,
  onDelete,
  onCreateInStatus,
}) {
  const board = el("div", { className: "todo-kanban" });
  const lanesWrap = el("div", {
    className: "todo-kanban__board",
    style: `--todo-lane-count: ${Math.max(statuses.length, 1)};`,
  });
  const handlers = { onMove, onComplete, onEdit, onDelete, onCreateInStatus };

  for (const status of statuses) {
    lanesWrap.append(renderLane(status, groups?.[status] ?? [], handlers));
  }

  board.append(lanesWrap);
  attachPointerDrag(board, onMove);

  queueMicrotask(() => {
    window.lucide?.createIcons?.();
  });

  return board;
}
