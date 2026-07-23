import test from "node:test";
import assert from "node:assert/strict";
import {
  boardStatusesForScope,
  filterTodosByScope,
  groupTodosByStatus,
  todoCardCapabilities,
  unpackTodoBoardSnapshot,
  unpackTodoCompletionReport,
} from "./todo-kanban-state.js";

test("groups every visible status and preserves stored order", () => {
  const groups = groupTodosByStatus([
    { id: 4, status: "backlog", boardSortOrder: 0 },
    { id: 3, status: "todo", boardSortOrder: 1 },
    { id: 1, status: "todo", boardSortOrder: 0 },
    { id: 2, status: "todo", boardSortOrder: 0 },
  ]);
  assert.deepEqual(Object.keys(groups), ["todo", "in_progress", "done"]);
  assert.deepEqual(groups.todo.map((todo) => todo.id), [1, 2, 3]);
});

test("today scope includes only current schedule date", () => {
  const visible = filterTodosByScope([{ id: 1, scheduleDate: "2026-07-10" }, { id: 2, scheduleDate: null }], "today", "2026-07-10");
  assert.deepEqual(visible.map((todo) => todo.id), [1]);
});

test("unpacks a board snapshot into its backend date and todo rows", () => {
  const snapshot = unpackTodoBoardSnapshot({
    today: "2026-07-15",
    todos: [{ id: 7, scheduleDate: "2026-07-15" }],
  });

  assert.equal(snapshot.today, "2026-07-15");
  assert.deepEqual(snapshot.todos.map((todo) => todo.id), [7]);
});

test("today keeps three lanes while week and all expose only open lanes", () => {
  assert.deepEqual(boardStatusesForScope("today"), ["todo", "in_progress", "done"]);
  assert.deepEqual(boardStatusesForScope("week"), ["todo", "in_progress"]);
  assert.deepEqual(boardStatusesForScope("all"), ["todo", "in_progress"]);
});

test("done todo capabilities allow delete only", () => {
  assert.deepEqual(todoCardCapabilities({ status: "done" }), {
    canComplete: false,
    canDelete: true,
    canDrag: false,
    canEdit: false,
    canReopen: false,
  });
});

test("validates completion report instead of synthesizing zeroes", () => {
  assert.throws(() => unpackTodoCompletionReport(null), TypeError);
  assert.throws(
    () => unpackTodoCompletionReport({
      completedThisWeek: 0,
      rangeStart: "2025-07-19",
      rangeEnd: "2026-07-18",
      dailyCompletions: null,
    }),
    TypeError,
  );
});

test("week scope filters open todos with a rolling 7-day window from today", () => {
  const visible = filterTodosByScope(
    [
      { id: 1, scheduleDate: "2026-07-12" },
      { id: 2, scheduleDate: "2026-07-13" },
      { id: 3, scheduleDate: "2026-07-19" },
      { id: 4, scheduleDate: "2026-07-20" },
      { id: 5, scheduleDate: "2026-07-22" },
      { id: 6, scheduleDate: null },
    ],
    "week",
    "2026-07-15",
  );

  // today..today+6 = 2026-07-15..2026-07-21
  assert.deepEqual(visible.map((todo) => todo.id), [3, 4]);
});
