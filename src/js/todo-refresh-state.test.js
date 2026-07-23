import test from "node:test";
import assert from "node:assert/strict";
import {
  clearLocalBoardRequestId,
  rememberLocalBoardRequestId,
  resetLocalBoardRequestIds,
  runTodoBoardSoftRefresh,
  setTodoBoardSoftRefresh,
  shouldIgnoreTodosChangedEvent,
  shouldRefreshTodoRoute,
  shouldRemountOnTodoChange,
} from "./todo-refresh-state.js";

test("refreshes only Todo views after an external todo mutation", () => {
  assert.equal(shouldRefreshTodoRoute("todo-board"), true);
  assert.equal(shouldRefreshTodoRoute("todo-dashboard"), true);
  assert.equal(shouldRefreshTodoRoute("overview"), false);
});

test("remounts dashboard but soft-refreshes the board", () => {
  assert.equal(shouldRemountOnTodoChange("todo-dashboard"), true);
  assert.equal(shouldRemountOnTodoChange("todo-board"), false);
  assert.equal(shouldRemountOnTodoChange("overview"), false);
});

test("board soft refresh invokes the registered handler", async () => {
  let calls = 0;
  setTodoBoardSoftRefresh(() => {
    calls += 1;
    return "ok";
  });
  assert.equal(await runTodoBoardSoftRefresh(), "ok");
  assert.equal(calls, 1);

  setTodoBoardSoftRefresh(null);
  assert.equal(runTodoBoardSoftRefresh(), undefined);
});

test("ignores todos-changed echo when requestId matches a local mutate", () => {
  resetLocalBoardRequestIds();
  rememberLocalBoardRequestId("req-1");

  assert.equal(
    shouldIgnoreTodosChangedEvent({ source: "board", requestId: "req-1" }),
    true,
  );
  // Consumed — second event with same id is not ignored.
  assert.equal(
    shouldIgnoreTodosChangedEvent({ source: "board", requestId: "req-1" }),
    false,
  );
});

test("does not ignore events without matching requestId", () => {
  resetLocalBoardRequestIds();
  rememberLocalBoardRequestId("req-local");

  assert.equal(shouldIgnoreTodosChangedEvent(null), false);
  assert.equal(shouldIgnoreTodosChangedEvent({}), false);
  assert.equal(shouldIgnoreTodosChangedEvent({ source: "board" }), false);
  assert.equal(
    shouldIgnoreTodosChangedEvent({ source: "overlay", requestId: null }),
    false,
  );
  assert.equal(
    shouldIgnoreTodosChangedEvent({ source: "board", requestId: "other" }),
    false,
  );
  // Local id still pending until matched or cleared.
  assert.equal(
    shouldIgnoreTodosChangedEvent({ source: "board", requestId: "req-local" }),
    true,
  );
});

test("clearLocalBoardRequestId removes a pending id without ignore", () => {
  resetLocalBoardRequestIds();
  rememberLocalBoardRequestId("req-fail");
  clearLocalBoardRequestId("req-fail");
  assert.equal(
    shouldIgnoreTodosChangedEvent({ source: "board", requestId: "req-fail" }),
    false,
  );
});
