import { el, clear } from "./core/dom.js";
import { createDurationInput } from "./components/duration-input.js";
import { formatDuration } from "./core/format.js";
import { isDragThresholdExceeded } from "./overlay-drag.js";
import { groupOverlayTodos } from "./overlay-state.js";
import {
  extendTodoDuration,
  notifyTodoTimerExpired,
} from "./services/todos.js";
import {
  overlayTimerSeconds,
  resumeDisplayBaseSec,
  collapsedOverlayClockText,
} from "./overlay-timer.js";
import { createOverlayTimerRuntime } from "./overlay-timer-runtime.js";

function invoke(cmd, args = {}) {
  const { invoke: tauriInvoke } = window.__TAURI__.core;
  return tauriInvoke(cmd, args);
}

async function listOverlayTodos() {
  return invoke("list_overlay_todos");
}

async function completeTodo(id) {
  return invoke("complete_todo", { id });
}

async function addTodoTime(todoId, durationSeconds, operationId) {
  return invoke("add_todo_time", {
    input: { todoId, durationSeconds, operationId },
  });
}

async function setOverlayPinned(pinned) {
  return invoke("set_overlay_pinned", { pinned });
}

async function getOverlayPreferences() {
  return invoke("get_overlay_preferences");
}

async function setOverlayCollapsed(collapsed, timerRunning = false) {
  return invoke("set_overlay_collapsed", { collapsed, timerRunning });
}

async function saveOverlayPosition() {
  return invoke("save_overlay_position");
}

function iconEl(name) {
  return el("i", { "data-lucide": name, "aria-hidden": "true" });
}

function iconButton({ lucide, title, onClick, className = "" }) {
  return el(
    "button",
    {
      className: `btn btn--ghost btn--icon ${className}`.trim(),
      type: "button",
      title,
      "aria-label": title,
      onClick,
    },
    [iconEl(lucide)],
  );
}

const root = document.getElementById("app");
const currentWindow = window.__TAURI__.window.getCurrentWindow();
let active = null;
let tickTimer = null;
let lastError = "";
let collapsed = false;
/** Last timer_running sent to set_overlay_collapsed while collapsed — avoid refresh loops. */
let lastCollapsedTimerRunning = null;
let dragActive = false;
let todaySecondsById = new Map();
let collapsedPointerStart = null;
let collapsedPointerId = null;
let collapsedDragCrossedThreshold = false;
let collapsedDragStarting = false;
let collapsedClickSuppressionTimer = null;

const timerRuntime = createOverlayTimerRuntime({
  persistDelta: async ({ todoId, durationSeconds, operationId }) => {
    await addTodoTime(todoId, durationSeconds, operationId);
    todaySecondsById.set(todoId, (todaySecondsById.get(todoId) ?? 0) + durationSeconds);
    clearPersistError();
  },
  notifyExpired: async ({ title }) => notifyTodoTimerExpired(title),
  onStateChange: (state) => {
    if (state.todoId != null && Number.isFinite(state.liveActualSeconds)) {
      todaySecondsById.set(
        state.todoId,
        Math.max(todaySecondsById.get(state.todoId) ?? 0, state.liveActualSeconds),
      );
    }
    active = state.running ? state : null;
    updateTimerDisplay();
    if (state.expired && !state.running) render().catch(reportError);
  },
  onError: reportError,
});

function reportError(err) {
  lastError = err?.message ?? String(err);
  console.error(err);
  const existing = root.querySelector(".todo-overlay__error");
  if (existing) {
    existing.textContent = lastError;
    return;
  }
  const banner = el("div", { className: "todo-overlay__error", text: lastError });
  const card = root.querySelector(".todo-overlay__card");
  const list = root.querySelector(".todo-overlay__list");
  if (card && list) card.insertBefore(banner, list);
  else root.append(banner);
}

function clearPersistError() {
  lastError = "";
  root.querySelector(".todo-overlay__error")?.remove();
}

function liveSeconds() {
  const state = timerRuntime.getState();
  return state.running ? state.liveActualSeconds : 0;
}

function flushDelta(reason = "manual") {
  return timerRuntime.flush(reason);
}

function stopTickUi() {
  if (tickTimer) {
    clearInterval(tickTimer);
    tickTimer = null;
  }
}

function startTickUi() {
  stopTickUi();
  tickTimer = setInterval(() => {
    timerRuntime.tick().catch(reportError);
  }, 1000);
}

function updateTimerDisplay() {
  const state = timerRuntime.getState();
  if (!state.running) return;
  const secs = state.liveActualSeconds;
  if (collapsed) {
    const node = root.querySelector(".todo-overlay__collapsed-clock");
    const text = collapsedOverlayClockText({
      running: true,
      liveSeconds: secs,
      estimatedDurationMinutes:
        state.targetSeconds == null ? null : state.targetSeconds / 60,
    });
    if (node && text != null) node.textContent = text;
    return;
  }
  const node = root.querySelector(
    `[data-todo-id="${state.todoId}"] .todo-overlay__timer-display`,
  );
  if (node) {
    const todo = node.closest("[data-todo-id]")?.dataset;
    const estimatedDurationMinutes = todo?.estimatedDurationMinutes
      ? Number(todo.estimatedDurationMinutes)
      : null;
    node.textContent = formatDuration(
      overlayTimerSeconds({
        running: true,
        liveSeconds: secs,
        todaySeconds: secs,
        estimatedDurationMinutes,
      }),
    );
  }
}

function actualSecondsFor(todo) {
  return Math.max(
    resumeDisplayBaseSec(todo.todaySeconds),
    resumeDisplayBaseSec(todaySecondsById.get(todo.id)),
  );
}

async function toggleTimer(todo) {
  if (active?.todoId === todo.id) {
    try {
      await timerRuntime.pause();
    } catch (err) {
      reportError(err);
      return;
    }
    active = null;
    stopTickUi();
    await render();
    return;
  }
  try {
    await timerRuntime.start({
      id: todo.id,
      title: todo.title,
      actualSeconds: actualSecondsFor(todo),
      estimatedDurationMinutes: todo.estimatedDurationMinutes,
    });
  } catch (err) {
    reportError(err);
    return;
  }
  if (timerRuntime.getState().running) startTickUi();
  else stopTickUi();
  await render();
}

async function beginDragging(event, { allowButton = false } = {}) {
  if (!allowButton && event.target.closest("button")) return false;
  dragActive = true;
  try {
    await currentWindow.startDragging();
    return true;
  } catch (err) {
    dragActive = false;
    reportError(err);
    return false;
  }
}

async function finishDragging() {
  if (!dragActive) return;
  dragActive = false;
  resetCollapsedGesture();
  scheduleCollapsedClickSuppressionClear();
  try {
    await saveOverlayPosition();
    clearPersistError();
  } catch (err) {
    reportError(err);
  }
}

function resetCollapsedGesture() {
  collapsedPointerStart = null;
  collapsedPointerId = null;
  collapsedDragStarting = false;
}

function scheduleCollapsedClickSuppressionClear() {
  clearTimeout(collapsedClickSuppressionTimer);
  collapsedClickSuppressionTimer = setTimeout(() => {
    collapsedDragCrossedThreshold = false;
  }, 0);
}

function onCollapsedPointerDown(event) {
  if (event.button !== 0 || collapsedPointerId != null) return;
  collapsedPointerStart = { clientX: event.clientX, clientY: event.clientY };
  collapsedPointerId = event.pointerId;
  collapsedDragCrossedThreshold = false;
  event.currentTarget.setPointerCapture(event.pointerId);
}

function onCollapsedPointerMove(event) {
  if (
    event.pointerId !== collapsedPointerId ||
    !collapsedPointerStart ||
    collapsedDragStarting ||
    collapsedDragCrossedThreshold ||
    !isDragThresholdExceeded(collapsedPointerStart, event)
  ) {
    return;
  }

  collapsedDragCrossedThreshold = true;
  collapsedDragStarting = true;
  beginDragging(event, { allowButton: true }).finally(() => {
    collapsedDragStarting = false;
  });
}

function onCollapsedPointerEnd(event) {
  if (event.pointerId !== collapsedPointerId) return;
  if (event.currentTarget.hasPointerCapture(event.pointerId)) {
    event.currentTarget.releasePointerCapture(event.pointerId);
  }
  resetCollapsedGesture();
  scheduleCollapsedClickSuppressionClear();
}

function onCollapsedClick(event) {
  if (collapsedDragCrossedThreshold) {
    event.preventDefault();
    event.stopPropagation();
    collapsedDragCrossedThreshold = false;
    return;
  }
  expandOverlay().catch(reportError);
}

async function collapseOverlay() {
  collapsed = true;
  lastCollapsedTimerRunning = Boolean(active);
  await render();
  try {
    await setOverlayCollapsed(true, lastCollapsedTimerRunning);
    clearPersistError();
  } catch (err) {
    reportError(err);
  }
}

async function expandOverlay() {
  collapsed = false;
  lastCollapsedTimerRunning = null;
  await render();
  try {
    await setOverlayCollapsed(false);
    clearPersistError();
  } catch (err) {
    reportError(err);
  }
}

async function unpinOverlay() {
  try {
    await timerRuntime.finalize("unpin");
  } catch (err) {
    reportError(err);
    return;
  }
  active = null;
  stopTickUi();
  try {
    await setOverlayPinned(false);
  } catch (err) {
    reportError(err);
  }
}

function renderCollapsed() {
  resetCollapsedGesture();
  clear(root);
  const running = Boolean(active);
  root.className = running
    ? "todo-overlay todo-overlay--collapsed todo-overlay--collapsed-running"
    : "todo-overlay todo-overlay--collapsed";

  const openLabel = running
    ? "Timer đang chạy — mở todo card"
    : "Mở todo card";
  const clockText = collapsedOverlayClockText({
    running,
    liveSeconds: liveSeconds(),
    estimatedDurationMinutes:
      active?.targetSeconds == null ? null : active.targetSeconds / 60,
  });
  const child =
    clockText != null
      ? el("span", { className: "todo-overlay__collapsed-clock", text: clockText })
      : iconEl("list-todo");

  root.append(
    el(
      "button",
      {
        className: "todo-overlay__expand",
        type: "button",
        title: openLabel,
        "aria-label": openLabel,
        onPointerDown: onCollapsedPointerDown,
        onPointerMove: onCollapsedPointerMove,
        onPointerUp: onCollapsedPointerEnd,
        onPointerCancel: onCollapsedPointerEnd,
        onClick: onCollapsedClick,
      },
      [child],
    ),
  );
  queueMicrotask(() => window.lucide?.createIcons?.());
}

async function reconcileActive(todos) {
  if (
    active &&
    !todos.some(
      (todo) =>
        todo.id === active.todoId &&
        (todo.status === "todo" || todo.status === "in_progress"),
    )
  ) {
    // Best-effort flush; always stop timer even if FK/delete already removed the todo.
    try {
      await timerRuntime.finalize("reconcile");
    } catch (err) {
      reportError(err);
    }
    active = null;
    stopTickUi();
  }
}

async function renderExpanded() {
  let todos = [];
  try {
    todos = await listOverlayTodos();
  } catch (err) {
    clear(root);
    root.className = "todo-overlay";
    root.append(el("div", { className: "todo-overlay__error", text: String(err) }));
    return;
  }

  await reconcileActive(todos);

  todaySecondsById = new Map(
    todos.map((todo) => {
      const fromDb = resumeDisplayBaseSec(todo.todaySeconds);
      const fromLocal = todaySecondsById.get(todo.id) ?? 0;
      return [todo.id, Math.max(fromDb, fromLocal)];
    }),
  );

  clear(root);
  root.className = "todo-overlay";

  const list = el("div", { className: "todo-overlay__list" });
  const card = el("div", { className: "todo-overlay__card" }, [
    el("header", { className: "todo-overlay__header", onPointerDown: beginDragging }, [
      el("strong", { text: "Việc cần làm" }),
      el("div", { className: "todo-overlay__header-actions" }, [
        iconButton({
          lucide: "panel-top-open",
          title: "Thu gọn",
          onClick: () => collapseOverlay().catch(reportError),
        }),
        iconButton({
          lucide: "pin-off",
          title: "Gỡ ghim",
          onClick: () => unpinOverlay().catch(reportError),
        }),
      ]),
    ]),
    list,
  ]);
  root.append(card);

  if (lastError) {
    card.insertBefore(el("div", { className: "todo-overlay__error", text: lastError }), list);
  }

  for (const group of groupOverlayTodos(todos)) {
    const section = el("section", { className: "todo-overlay__section" }, [
      el("div", { className: "todo-overlay__section-header" }, [
        el("span", {
          className: `todo-overlay__status-dot todo-overlay__status-dot--${group.status}`,
        }),
        el("strong", { text: group.label }),
        el("span", {
          className: "todo-overlay__section-count",
          text: String(group.todos.length),
        }),
      ]),
    ]);
    if (group.todos.length === 0) {
      section.append(
        el("p", { className: "todo-overlay__section-empty", text: group.emptyCopy }),
      );
    } else {
      for (const todo of group.todos) {
        section.append(
          todo.status === "done" ? renderDoneTodoRow(todo) : renderOpenTodoRow(todo),
        );
      }
    }
    list.append(section);
  }

  queueMicrotask(() => window.lucide?.createIcons?.());
}

function renderDoneTodoRow(todo) {
  return el("div", { className: "todo-overlay__row todo-overlay__row--done" }, [
    el("span", { className: "todo-overlay__title", text: todo.title }),
    el("span", {
      className: "todo-overlay__timer-display",
      text: formatDuration(
        overlayTimerSeconds({
          running: false,
          liveSeconds: 0,
          todaySeconds: todaySecondsById.get(todo.id) ?? todo.todaySeconds,
        }),
      ),
    }),
  ]);
}

function renderOpenTodoRow(todo) {
  const running = active?.todoId === todo.id;
  const actualSeconds = running
    ? timerRuntime.getState().liveActualSeconds
    : actualSecondsFor(todo);
  const targetSeconds = Number(todo.estimatedDurationMinutes) * 60;
  const expired =
    Number.isFinite(targetSeconds) && targetSeconds > 0 && actualSeconds >= targetSeconds;
  const row = el("div", {
    className: `todo-overlay__row${running ? " todo-overlay__row--active" : ""}`,
  });
  row.dataset.todoId = String(todo.id);
  if (todo.estimatedDurationMinutes != null) {
    row.dataset.estimatedDurationMinutes = String(todo.estimatedDurationMinutes);
  }

  row.append(
    el("span", { className: "todo-overlay__title", text: todo.title }),
    el("span", {
      className: "todo-overlay__timer-display",
      text: formatDuration(
        overlayTimerSeconds({
          running,
          liveSeconds: running ? timerRuntime.getState().liveActualSeconds : 0,
          todaySeconds: actualSeconds,
          estimatedDurationMinutes: todo.estimatedDurationMinutes,
        }),
      ),
    }),
    iconButton({
      lucide: running ? "pause" : "play",
      title: running ? "Tạm dừng timer" : "Bắt đầu timer",
      onClick: () => toggleTimer(todo),
    }),
    iconButton({
      lucide: "check",
      title: "Hoàn thành",
      className: "btn--primary",
      onClick: async () => {
        if (active?.todoId === todo.id) {
          try {
            await timerRuntime.finalize("complete");
          } catch (err) {
            reportError(err);
            return;
          }
          active = null;
          stopTickUi();
        }
        try {
          await completeTodo(todo.id);
          await render();
        } catch (err) {
          reportError(err);
        }
      },
    }),
  );

  if (expired && !running) {
    const extension = createDurationInput({
      idPrefix: `todo-overlay-extend-${todo.id}`,
      label: "Tăng thêm thời gian",
      required: true,
    });
    row.append(
      el("div", { className: "todo-overlay__extension" }, [
        extension.block,
        el("button", {
          className: "btn btn--ghost",
          type: "button",
          text: "Cộng thời gian",
          onClick: async () => {
            if (!extension.validate()) return;
            try {
              await extendTodoDuration(todo.id, extension.readMinutes());
              await render();
            } catch (err) {
              reportError(err);
            }
          },
        }),
      ]),
    );
  }
  return row;
}

async function render() {
  if (collapsed) {
    try {
      const todos = await listOverlayTodos();
      await reconcileActive(todos);
    } catch (err) {
      reportError(err);
    }
    renderCollapsed();
    const running = Boolean(active);
    if (lastCollapsedTimerRunning !== running) {
      lastCollapsedTimerRunning = running;
      setOverlayCollapsed(true, running).catch(reportError);
    }
    return;
  }
  await renderExpanded();
}

async function boot() {
  try {
    const prefs = await getOverlayPreferences();
    collapsed = Boolean(prefs?.collapsed);
  } catch (err) {
    reportError(err);
  }

  await render();

  try {
    const { listen } = window.__TAURI__.event;
    await listen("todo-overlay-refresh", () => {
      render().catch(reportError);
    });
    await listen("todo-overlay-error", (event) => {
      reportError(new Error(String(event.payload ?? "Không lưu được vị trí overlay")));
    });
  } catch (err) {
    reportError(err);
  }

  window.addEventListener("beforeunload", () => {
    timerRuntime.finalize("beforeunload").catch(reportError);
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) flushDelta("visibility").catch(reportError);
  });
  // Drag may end outside the webview; also finalize when focus returns.
  window.addEventListener("pointerup", () => {
    finishDragging().catch(reportError);
  });
  window.addEventListener("pointercancel", () => {
    finishDragging().catch(reportError);
  });
  window.addEventListener("focus", () => {
    finishDragging().catch(reportError);
  });
}

boot().catch(reportError);
