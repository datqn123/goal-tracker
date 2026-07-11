import { el, clear } from "./core/dom.js";
import { formatDuration } from "./core/format.js";
import { isDragThresholdExceeded } from "./overlay-drag.js";
import { selectEncouragement } from "./overlay-state.js";
import { overlayTimerSeconds, resumeDisplayBaseSec } from "./overlay-timer.js";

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

async function addTodoTime(todoId, durationSeconds) {
  return invoke("add_todo_time", { input: { todoId, durationSeconds } });
}

async function setOverlayPinned(pinned) {
  return invoke("set_overlay_pinned", { pinned });
}

async function getOverlayPreferences() {
  return invoke("get_overlay_preferences");
}

async function setOverlayCollapsed(collapsed) {
  return invoke("set_overlay_collapsed", { collapsed });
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
let active = null; // { todoId, segmentStartedAtMs, displayBaseSec }
let flushChain = Promise.resolve();
let tickTimer = null;
let flushTimer = null;
let lastError = "";
let activeOrphaned = false;
let collapsed = false;
let wasEmpty = false;
let encouragement = null;
let dragActive = false;
let todaySecondsById = new Map();
let collapsedPointerStart = null;
let collapsedPointerId = null;
let collapsedDragCrossedThreshold = false;
let collapsedDragStarting = false;
let collapsedClickSuppressionTimer = null;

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
  if (!active) return 0;
  return active.displayBaseSec + Math.floor((Date.now() - active.segmentStartedAtMs) / 1000);
}

function flushDelta() {
  const operation = flushChain.then(async () => {
    if (!active) return;
    const now = Date.now();
    const delta = Math.floor((now - active.segmentStartedAtMs) / 1000);
    if (delta <= 0) return;
    await addTodoTime(active.todoId, delta);
    active.segmentStartedAtMs = now;
    active.displayBaseSec += delta;
    clearPersistError();
  });
  flushChain = operation.catch(() => undefined);
  return operation;
}

function stopTickUi() {
  if (tickTimer) {
    clearInterval(tickTimer);
    tickTimer = null;
  }
  if (flushTimer) {
    clearInterval(flushTimer);
    flushTimer = null;
  }
}

function startTickUi() {
  stopTickUi();
  tickTimer = setInterval(() => {
    const node = root.querySelector(
      `[data-todo-id="${active?.todoId}"] .todo-overlay__timer-display`,
    );
    if (node) node.textContent = formatDuration(liveSeconds());
  }, 1000);
  flushTimer = setInterval(() => {
    flushDelta()
      .then(() => {
        if (!activeOrphaned) return;
        active = null;
        activeOrphaned = false;
        stopTickUi();
        render().catch(reportError);
      })
      .catch(reportError);
  }, 10000);
}

async function toggleTimer(todoId) {
  if (active?.todoId === todoId) {
    try {
      await flushDelta();
    } catch (err) {
      reportError(err);
      return;
    }
    const pausedSec = active?.displayBaseSec ?? 0;
    todaySecondsById.set(
      todoId,
      Math.max(todaySecondsById.get(todoId) ?? 0, pausedSec),
    );
    active = null;
    activeOrphaned = false;
    stopTickUi();
    await render();
    return;
  }
  try {
    await flushDelta();
  } catch (err) {
    reportError(err);
    return;
  }
  if (active) {
    todaySecondsById.set(
      active.todoId,
      Math.max(todaySecondsById.get(active.todoId) ?? 0, active.displayBaseSec),
    );
    active = null;
    activeOrphaned = false;
    stopTickUi();
  }
  active = {
    todoId,
    segmentStartedAtMs: Date.now(),
    displayBaseSec: resumeDisplayBaseSec(todaySecondsById.get(todoId)),
  };
  activeOrphaned = false;
  startTickUi();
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
  await render();
  try {
    await setOverlayCollapsed(true);
    clearPersistError();
  } catch (err) {
    reportError(err);
  }
}

async function expandOverlay() {
  collapsed = false;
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
    await flushDelta();
  } catch (err) {
    reportError(err);
    return;
  }
  active = null;
  activeOrphaned = false;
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
  root.className = "todo-overlay todo-overlay--collapsed";
  root.append(
    el("button", {
      className: "todo-overlay__expand",
      type: "button",
      title: "Mở todo card",
      "aria-label": "Mở todo card",
      onPointerDown: onCollapsedPointerDown,
      onPointerMove: onCollapsedPointerMove,
      onPointerUp: onCollapsedPointerEnd,
      onPointerCancel: onCollapsedPointerEnd,
      onClick: onCollapsedClick,
    }, [iconEl("list-todo")]),
  );
  queueMicrotask(() => window.lucide?.createIcons?.());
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

  if (active && !todos.some((todo) => todo.id === active.todoId)) {
    try {
      await flushDelta();
      active = null;
      activeOrphaned = false;
      stopTickUi();
    } catch (err) {
      activeOrphaned = true;
      reportError(err);
    }
  }

  const isEmpty = todos.length === 0;
  encouragement = selectEncouragement(encouragement, wasEmpty, isEmpty);
  wasEmpty = isEmpty;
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

  if (isEmpty) {
    list.append(
      el("div", { className: "todo-overlay__empty" }, [
        el("p", { className: "todo-overlay__empty-title", text: "Chưa có việc cần làm" }),
        el("p", { className: "todo-overlay__empty-message", text: encouragement ?? "" }),
      ]),
    );
    queueMicrotask(() => window.lucide?.createIcons?.());
    return;
  }

  for (const todo of todos) {
    const running = active?.todoId === todo.id;
    const row = el("div", {
      className: `todo-overlay__row${running ? " todo-overlay__row--active" : ""}`,
    });
    row.dataset.todoId = String(todo.id);

    row.append(
      el("span", { className: "todo-overlay__title", text: todo.title }),
      el("span", {
        className: "todo-overlay__timer-display",
        text: formatDuration(
          overlayTimerSeconds({
            running,
            liveSeconds: liveSeconds(),
            todaySeconds: todaySecondsById.get(todo.id) ?? todo.todaySeconds,
          }),
        ),
      }),
      iconButton({
        lucide: running ? "pause" : "play",
        title: running ? "Tạm dừng timer" : "Bắt đầu timer",
        onClick: () => toggleTimer(todo.id),
      }),
      iconButton({
        lucide: "check",
        title: "Hoàn thành",
        className: "btn--primary",
        onClick: async () => {
          if (active?.todoId === todo.id) {
            try {
              await flushDelta();
            } catch (err) {
              reportError(err);
              return;
            }
            active = null;
            activeOrphaned = false;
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
    list.append(row);
  }

  queueMicrotask(() => window.lucide?.createIcons?.());
}

async function render() {
  if (collapsed) {
    renderCollapsed();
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
    flushDelta().catch(reportError);
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) flushDelta().catch(reportError);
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
