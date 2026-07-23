export const KANBAN_STATUSES = ["todo", "in_progress", "done"];
export const OPEN_KANBAN_STATUSES = ["todo", "in_progress"];

export function boardStatusesForScope(scope) {
  return scope === "today" ? [...KANBAN_STATUSES] : [...OPEN_KANBAN_STATUSES];
}

export function todoCardCapabilities(todo) {
  const done = todo?.status === "done";
  return {
    canComplete: !done,
    canDelete: true,
    canDrag: !done,
    canEdit: !done,
    canReopen: false,
  };
}

export function unpackTodoCompletionReport(report) {
  const valid =
    report &&
    Number.isInteger(report.completedThisWeek) &&
    report.completedThisWeek >= 0 &&
    typeof report.rangeStart === "string" &&
    typeof report.rangeEnd === "string" &&
    report.rangeStart <= report.rangeEnd &&
    Array.isArray(report.dailyCompletions) &&
    report.dailyCompletions.every(
      (day) =>
        typeof day?.date === "string" &&
        Number.isInteger(day.completed) &&
        day.completed >= 0,
    );
  if (!valid) throw new TypeError("Báo cáo hoàn thành Todo không hợp lệ");
  return report;
}

function addDaysIso(iso, delta) {
  const d = new Date(`${iso}T12:00:00`);
  d.setDate(d.getDate() + delta);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function unpackTodoBoardSnapshot(snapshot) {
  if (!snapshot || typeof snapshot.today !== "string" || !Array.isArray(snapshot.todos)) {
    throw new TypeError("Todo board snapshot không hợp lệ");
  }
  return { today: snapshot.today, todos: snapshot.todos };
}

export function groupTodosByStatus(todos) {
  const groups = Object.fromEntries(KANBAN_STATUSES.map((status) => [status, []]));
  for (const todo of todos) {
    if (!KANBAN_STATUSES.includes(todo.status)) continue;
    groups[todo.status].push(todo);
  }
  for (const status of KANBAN_STATUSES) {
    groups[status].sort(
      (a, b) =>
        Number(a.boardSortOrder) - Number(b.boardSortOrder) || Number(a.id) - Number(b.id),
    );
  }
  return groups;
}

export function filterTodosByScope(todos, scope, today) {
  if (scope === "all") return [...todos];
  if (scope === "today") {
    return todos.filter((todo) => todo.scheduleDate === today);
  }
  if (scope === "week") {
    // Rolling 7 days from today (open-lane filter). Completion stats use Mon–today separately.
    const end = addDaysIso(today, 6);
    return todos.filter((todo) => {
      const date = todo.scheduleDate;
      return date != null && date >= today && date <= end;
    });
  }
  return [...todos];
}

export function matchesTodoQuery(todo, query) {
  const q = String(query ?? "").trim().toLowerCase();
  if (!q) return true;
  const title = String(todo.title ?? "").toLowerCase();
  const notes = String(todo.notes ?? "").toLowerCase();
  return title.includes(q) || notes.includes(q);
}
