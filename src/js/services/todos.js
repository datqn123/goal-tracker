import { invoke } from "./api.js";

export const listKanbanTodos = () => invoke("list_kanban_todos");

export const moveTodo = (todoId, status, orderedTodoIds, requestId) =>
  invoke("move_todo", {
    input: { todoId, status, orderedTodoIds },
    requestId: requestId ?? null,
  });

export function createTodo(input, requestId) {
  return invoke("create_todo", { input, requestId: requestId ?? null });
}

export function updateTodo(id, input, requestId) {
  return invoke("update_todo", { id, input, requestId: requestId ?? null });
}

export function extendTodoDuration(todoId, additionalMinutes, requestId) {
  return invoke("extend_todo_duration", {
    todoId,
    additionalMinutes,
    requestId: requestId ?? null,
  });
}

export function notifyTodoTimerExpired(title) {
  return invoke("notify_todo_timer_expired", { title });
}

export function deleteTodo(id, requestId) {
  return invoke("delete_todo", { id, requestId: requestId ?? null });
}

export function completeTodo(id, requestId) {
  return invoke("complete_todo", { id, requestId: requestId ?? null });
}

export function scheduleTodo(todoId, scheduleDate, requestId) {
  return invoke("schedule_todo", {
    input: { todoId, scheduleDate },
    requestId: requestId ?? null,
  });
}

export function unscheduleTodo(todoId, requestId) {
  return invoke("unschedule_todo", { todoId, requestId: requestId ?? null });
}

export function addTodoTime(todoId, durationSeconds) {
  return invoke("add_todo_time", { input: { todoId, durationSeconds } });
}

export function getTodoOverviewReport() {
  return invoke("get_todo_overview_report");
}

export function getTodoCompletionReport() {
  return invoke("get_todo_completion_report");
}

export function getOverlayPinned() {
  return invoke("get_overlay_pinned");
}

export function setOverlayPinned(pinned) {
  return invoke("set_overlay_pinned", { pinned });
}
