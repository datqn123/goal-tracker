import test from "node:test";
import assert from "node:assert/strict";
import { filterTodosByScope, groupTodosByStatus } from "./todo-kanban-state.js";

test("groups every visible status and preserves stored order", () => {
  const groups = groupTodosByStatus([
    { id: 2, status: "todo", boardSortOrder: 1 },
    { id: 1, status: "todo", boardSortOrder: 0 },
  ]);
  assert.deepEqual(groups.todo.map((todo) => todo.id), [1, 2]);
});

test("today scope includes only current schedule date", () => {
  const visible = filterTodosByScope([{ id: 1, scheduleDate: "2026-07-10" }, { id: 2, scheduleDate: null }], "today", "2026-07-10");
  assert.deepEqual(visible.map((todo) => todo.id), [1]);
});
