import { invoke } from "./api.js";

export function listInboxTodos() {
  return invoke("list_inbox_todos");
}

export const listKanbanTodos = () => invoke("list_kanban_todos");

export const moveTodo = (todoId, status, orderedTodoIds) =>
  invoke("move_todo", { input: { todoId, status, orderedTodoIds } });

export function listTodosForDate(date, openOnly = false) {
  return invoke("list_todos_for_date", { date, openOnly });
}

export function createTodo(input) {
  return invoke("create_todo", { input });
}

export function updateTodo(id, input) {
  return invoke("update_todo", { id, input });
}

export function deleteTodo(id) {
  return invoke("delete_todo", { id });
}

export function completeTodo(id) {
  return invoke("complete_todo", { id });
}

export function reopenTodo(id) {
  return invoke("reopen_todo", { id });
}

export function cancelTodo(id) {
  return invoke("cancel_todo", { id });
}

export function scheduleTodo(todoId, scheduleDate) {
  return invoke("schedule_todo", { input: { todoId, scheduleDate } });
}

export function unscheduleTodo(todoId) {
  return invoke("unschedule_todo", { todoId });
}

export function reorderTodos(scheduleDate, todoIds) {
  return invoke("reorder_todos", { input: { scheduleDate, todoIds } });
}

export function addTodoTime(todoId, durationSeconds) {
  return invoke("add_todo_time", { input: { todoId, durationSeconds } });
}

export function getTodoOverviewReport() {
  return invoke("get_todo_overview_report");
}

export function getOverlayPinned() {
  return invoke("get_overlay_pinned");
}

export function setOverlayPinned(pinned) {
  return invoke("set_overlay_pinned", { pinned });
}
