export const KANBAN_STATUSES = ["todo", "in_progress", "done"];

function addDaysIso(iso, delta) {
  const d = new Date(`${iso}T12:00:00`);
  d.setDate(d.getDate() + delta);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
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
