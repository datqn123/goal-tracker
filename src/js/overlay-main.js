import { el, clear } from "./core/dom.js";
import { formatDuration, todayIso } from "./core/format.js";

function invoke(cmd, args = {}) {
  const { invoke: tauriInvoke } = window.__TAURI__.core;
  return tauriInvoke(cmd, args);
}

async function listToday() {
  return invoke("list_todos_for_date", { date: todayIso(), openOnly: true });
}

async function completeTodo(id) {
  return invoke("complete_todo", { id });
}

async function reorderTodos(todoIds) {
  return invoke("reorder_todos", {
    input: { scheduleDate: todayIso(), todoIds },
  });
}

async function addTodoTime(todoId, durationSeconds) {
  return invoke("add_todo_time", { input: { todoId, durationSeconds } });
}

async function setOverlayPinned(pinned) {
  return invoke("set_overlay_pinned", { pinned });
}

const root = document.getElementById("app");
let active = null; // { todoId, segmentStartedAtMs, displayBaseSec }
let flushChain = Promise.resolve();
let tickTimer = null;
let flushTimer = null;
let dragId = null;
let lastError = "";
let activeOrphaned = false;

function reportError(err) {
  lastError = err?.message ?? String(err);
  console.error(err);
  const existing = root.querySelector(".todo-overlay__error");
  if (existing) {
    existing.textContent = lastError;
    return;
  }
  const banner = el("div", { className: "todo-overlay__error", text: lastError });
  const list = root.querySelector(".todo-overlay__list");
  if (list) root.insertBefore(banner, list);
  else root.append(banner);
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
      lastError = "";
      root.querySelector(".todo-overlay__error")?.remove();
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
    const node = root.querySelector(`[data-todo-id="${active?.todoId}"] .todo-overlay__timer-display`);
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
  active = { todoId, segmentStartedAtMs: Date.now(), displayBaseSec: 0 };
  activeOrphaned = false;
  startTickUi();
  await render();
}

async function render() {
  let todos = [];
  try {
    todos = await listToday();
  } catch (err) {
    clear(root);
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

  clear(root);
  const list = el("div", { className: "todo-overlay__list" });

  root.append(
    el("header", { className: "todo-overlay__header" }, [
      el("strong", { text: "Today" }),
      el("button", {
        className: "btn btn--sm btn--ghost",
        type: "button",
        text: "Gỡ",
        onClick: async () => {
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
        },
      }),
    ]),
    list,
  );
  if (lastError) {
    root.insertBefore(
      el("div", { className: "todo-overlay__error", text: lastError }),
      list,
    );
  }

  if (todos.length === 0) {
    list.append(el("p", { className: "todo-overlay__empty", text: "Không còn việc Today" }));
    return;
  }

  for (const todo of todos) {
    const running = active?.todoId === todo.id;
    const row = el("div", {
      className: `todo-overlay__row${running ? " todo-overlay__row--active" : ""}`,
      draggable: "true",
    });
    row.dataset.todoId = String(todo.id);

    row.addEventListener("dragstart", () => {
      dragId = todo.id;
    });
    row.addEventListener("dragover", (e) => e.preventDefault());
    row.addEventListener("drop", async (e) => {
      e.preventDefault();
      if (dragId == null || dragId === todo.id) return;
      const ids = todos.map((t) => t.id).filter((id) => id !== dragId);
      const idx = ids.indexOf(todo.id);
      ids.splice(idx, 0, dragId);
      try {
        await reorderTodos(ids);
        await render();
      } catch (err) {
        reportError(err);
      }
    });

    row.append(
      el("span", { className: "todo-overlay__title", text: todo.title }),
      el("span", {
        className: "todo-overlay__timer-display",
        text: formatDuration(running ? liveSeconds() : 0),
      }),
      el("button", {
        className: "btn btn--sm btn--ghost",
        type: "button",
        text: running ? "⏸" : "▶",
        title: "Timer",
        onClick: () => toggleTimer(todo.id),
      }),
      el("button", {
        className: "btn btn--sm btn--primary",
        type: "button",
        text: "✓",
        title: "Hoàn thành",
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
}

async function boot() {
  await render();
  try {
    const { listen } = window.__TAURI__.event;
    await listen("todo-overlay-refresh", () => {
      render().catch(reportError);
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
}

boot().catch(reportError);
