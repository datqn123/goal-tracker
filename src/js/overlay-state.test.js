import test from "node:test";
import assert from "node:assert/strict";
import {
  COLLAPSED_SIZE,
  EXPANDED_SIZE,
  groupOverlayTodos,
} from "./overlay-state.js";

test("overlay card uses fixed expanded and collapsed sizes", () => {
  assert.deepEqual(EXPANDED_SIZE, { width: 360, height: 480 });
  assert.deepEqual(COLLAPSED_SIZE, { width: 48, height: 48 });
});

test("groups overlay todos in the fixed display order and keeps empty sections", () => {
  const groups = groupOverlayTodos([
    { id: 1, status: "todo" },
    { id: 2, status: "done" },
    { id: 3, status: "in_progress" },
    { id: 4, status: "todo" },
    { id: 5, status: "cancelled" },
  ]);

  assert.deepEqual(groups.map((group) => group.status), ["in_progress", "todo", "done"]);
  assert.deepEqual(groups[0].todos.map((todo) => todo.id), [3]);
  assert.deepEqual(groups[1].todos.map((todo) => todo.id), [1, 4]);
  assert.deepEqual(groups[2].todos.map((todo) => todo.id), [2]);

  const withEmpty = groupOverlayTodos([{ id: 9, status: "todo" }]);
  assert.deepEqual(withEmpty.map((group) => group.status), ["in_progress", "todo", "done"]);
  assert.deepEqual(withEmpty[0].todos, []);
  assert.deepEqual(withEmpty[1].todos.map((todo) => todo.id), [9]);
  assert.deepEqual(withEmpty[2].todos, []);
});
