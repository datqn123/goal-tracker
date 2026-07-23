export function shouldRefreshTodoRoute(routeName) {
  return routeName === "todo-board" || routeName === "todo-dashboard";
}

/** Dashboard has no soft-reload hook; remount via navigate. Board uses soft refresh. */
export function shouldRemountOnTodoChange(routeName) {
  return routeName === "todo-dashboard";
}

let todoBoardSoftRefresh = null;

/** Recent board mutate requestIds waiting to be matched against todos-changed echoes. */
const pendingLocalBoardRequestIds = new Set();

export function setTodoBoardSoftRefresh(handler) {
  todoBoardSoftRefresh = typeof handler === "function" ? handler : null;
}

export function runTodoBoardSoftRefresh() {
  return todoBoardSoftRefresh?.();
}

/** Remember a board mutate requestId so the matching todos-changed echo can be ignored. */
export function rememberLocalBoardRequestId(requestId) {
  if (typeof requestId === "string" && requestId.length > 0) {
    pendingLocalBoardRequestIds.add(requestId);
  }
}

/** Drop a pending id (e.g. mutate failed before echo). */
export function clearLocalBoardRequestId(requestId) {
  if (typeof requestId === "string") {
    pendingLocalBoardRequestIds.delete(requestId);
  }
}

/**
 * True when this event is an echo of a recent local board mutate.
 * Consumes the matching requestId so it cannot stick forever.
 */
export function shouldIgnoreTodosChangedEvent(payload) {
  const requestId = payload?.requestId;
  if (typeof requestId !== "string" || requestId.length === 0) {
    return false;
  }
  if (!pendingLocalBoardRequestIds.has(requestId)) {
    return false;
  }
  pendingLocalBoardRequestIds.delete(requestId);
  return true;
}

/** Test helper — empty pending set. */
export function resetLocalBoardRequestIds() {
  pendingLocalBoardRequestIds.clear();
}
