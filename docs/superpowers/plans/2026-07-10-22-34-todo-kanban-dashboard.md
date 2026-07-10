# Todo Kanban and Dashboard Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the date-column Todo Board with a persisted Kanban workflow and refresh the Todo Dashboard from the same status and priority data.

**Architecture:** Rebuild the SQLite `todos` table in place to support four visible workflow states plus the existing hidden `cancelled` state, a priority, and a per-lane sort order. Expose focused Tauri commands for board reads and atomic moves; the vanilla-JS board groups the returned list into lanes, while the dashboard renders server-calculated aggregates.

**Tech Stack:** Tauri 2, Rust, rusqlite/SQLite, vanilla ES modules, Chart.js, Node built-in test runner, CSS custom properties, Lucide browser bundle.

---

## Planned File Structure

- Modify: `src-tauri/src/db/schema.rs` - migrate the `todos` table and verify migration behavior.
- Modify: `src-tauri/src/models/todo.rs` - add workflow, priority, board inputs, and dashboard aggregate DTOs.
- Modify: `src-tauri/src/db/todos.rs` - read Kanban rows, validate inputs, persist moves, and retain completion history.
- Modify: `src-tauri/src/commands/todos.rs` - expose board and move commands.
- Modify: `src-tauri/src/lib.rs` - register the new Tauri commands.
- Modify: `src-tauri/src/db/todo_overview.rs` - compute current-work and priority aggregates.
- Modify: `src/js/services/todos.js` - call the new commands.
- Create: `src/js/components/todo-kanban.js` - render focused lanes, task cards, and drag/drop behavior.
- Create: `src/js/components/todo-kanban-state.js` - pure status, grouping, and scope-filter helpers.
- Create: `src/js/components/todo-kanban-state.test.js` - Node tests for pure board state behavior.
- Modify: `src/js/views/todo-board-view.js` - compose the Kanban workspace and edit/create flows.
- Modify: `src/js/views/todo-dashboard-view.js` - render the redesigned report view.
- Modify: `src/styles/views.css` - replace date-board styles with responsive Kanban and dashboard styles.
- Modify: `src/index.html`, `package.json`, `package-lock.json` - ship the local Lucide browser bundle for icon controls.

### Task 1: Add migration coverage before changing the schema

**Files:**
- Modify: `src-tauri/src/db/schema.rs`

- [ ] **Step 1: Add a failing migration test for a legacy Todo database**

```rust
#[test]
fn init_migrates_legacy_todo_statuses_and_priority() {
    let conn = open(std::path::Path::new(":memory:")).unwrap();
    conn.execute_batch(
        "CREATE TABLE todos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL, notes TEXT,
            status TEXT NOT NULL CHECK(status IN ('open','done','cancelled')),
            created_at TEXT NOT NULL, completed_at TEXT, updated_at TEXT NOT NULL
        );
        INSERT INTO todos VALUES
          (1, 'Open', NULL, 'open', '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00'),
          (2, 'Done', NULL, 'done', '2026-07-10T00:00:00+07:00', '2026-07-10T01:00:00+07:00', '2026-07-10T01:00:00+07:00');"
    ).unwrap();

    init(&conn).unwrap();

    let rows: Vec<(String, String)> = conn.prepare("SELECT status, priority FROM todos ORDER BY id")
        .unwrap().query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap().map(Result::unwrap).collect();
    assert_eq!(rows, vec![("backlog".into(), "medium".into()), ("done".into(), "medium".into())]);
}
```

- [ ] **Step 2: Run the focused test to verify it fails**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml schema::tests::init_migrates_legacy_todo_statuses_and_priority`

Expected: FAIL because `priority` and the `backlog` status do not exist.

- [ ] **Step 3: Rebuild only legacy `todos` tables during schema initialization**

Add `is_legacy_todo_schema` that reads `sqlite_master.sql` and returns true when the status check still contains `'open'`. When true, temporarily disable foreign keys, create `todos_next` with `status CHECK(status IN ('backlog','todo','in_progress','done','cancelled'))`, `priority CHECK(priority IN ('high','medium','low')) DEFAULT 'medium'`, and `board_sort_order INTEGER NOT NULL DEFAULT 0`; copy all rows with this mapping:

```sql
CASE status
  WHEN 'open' THEN 'backlog'
  ELSE status
END
```

Then drop `todos`, rename `todos_next` to `todos`, recreate indexes `idx_todos_status_order` and `idx_todos_priority`, and re-enable foreign keys. For databases already using the new check, add missing `priority` and `board_sort_order` columns with `has_column` and backfill `priority = 'medium'` before creating indexes.

- [ ] **Step 4: Run the schema test suite**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml schema::tests`

Expected: PASS, including both existing table-creation tests and the legacy migration test.

- [ ] **Step 5: Commit the schema migration**

```bash
rtk git add src-tauri/src/db/schema.rs
rtk git commit -m "feat: migrate todos to kanban workflow"
```

### Task 2: Extend Todo DTOs and persistence behavior with tests

**Files:**
- Modify: `src-tauri/src/models/todo.rs`
- Modify: `src-tauri/src/db/todos.rs`

- [ ] **Step 1: Add failing database tests for creation, moves, and completion without a schedule**

Add tests that assert all three contracts:

```rust
assert_eq!(inserted.status, "backlog");
assert_eq!(inserted.priority, "medium");

move_to_status(&conn, id, "in_progress", &[id]).unwrap();
assert_eq!(get_by_id(&conn, id).unwrap().status, "in_progress");

complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();
assert_eq!(get_by_id(&conn, id).unwrap().status, "done");
```

Also assert that an invalid priority or status returns `DbError::Logic`, and that a scheduled pending assignment changes to `done` when its todo is completed.

- [ ] **Step 2: Run the focused persistence tests to verify they fail**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml db::todos::tests`

Expected: FAIL because the model has no priority or Kanban move API.

- [ ] **Step 3: Define the exact DTOs and validation helpers**

Extend `Todo` and input types as follows:

```rust
pub struct Todo {
    // existing fields
    pub priority: String,
    pub board_sort_order: i64,
}

pub struct UpdateTodoInput {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub priority: Option<String>,
}

pub struct MoveTodoInput {
    pub todo_id: i64,
    pub status: String,
    pub ordered_todo_ids: Vec<i64>,
}
```

Add `validate_status` for `backlog|todo|in_progress|done` and `validate_priority` for `high|medium|low`. Keep `cancelled` valid only for internal deletion logic, not a board-move destination.

- [ ] **Step 4: Implement the persistence operations**

Update every Todo row mapper and select to include `priority` and `board_sort_order`. Make `insert` save `backlog`, `medium`, and a final lane order. Add `list_kanban` to return every non-cancelled todo with its current assignment metadata, ordered by a fixed lane order and `board_sort_order`.

Implement the move as one transaction:

```rust
pub fn move_to_status(conn: &Connection, todo_id: i64, status: &str, ids: &[i64]) -> DbResult<Vec<Todo>> {
    validate_status(status)?;
    if !ids.contains(&todo_id) { return Err(DbError::Logic("Danh sach thu tu thieu todo da keo".into())); }
    // Verify every id is non-cancelled and has the destination status after updating todo_id.
    // Set status on todo_id, then set board_sort_order from enumerate(ids), then commit.
    list_kanban(conn)
}
```

Update `update_title_notes` to apply `priority` only after validation. Change `complete_flow` to accept any non-cancelled, non-done todo, move it to `done`, and mark its current pending assignment done only when one exists. Change `reopen_flow` to set `backlog`, clear `completed_at`, and retain the existing behavior that removes the current assignment.

- [ ] **Step 5: Run the focused persistence tests**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml db::todos::tests`

Expected: PASS.

- [ ] **Step 6: Commit the model and persistence changes**

```bash
rtk git add src-tauri/src/models/todo.rs src-tauri/src/db/todos.rs
rtk git commit -m "feat: persist todo workflow and priority"
```

### Task 3: Expose the Kanban read and move contract to the frontend

**Files:**
- Modify: `src-tauri/src/commands/todos.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/js/services/todos.js`

- [ ] **Step 1: Add a command-level test for an invalid board move**

Use the existing in-memory connection setup to call the command/persistence boundary with `status: "cancelled"`; assert the error text identifies an invalid workflow status and the stored Todo remains unchanged.

- [ ] **Step 2: Run the focused command tests to verify the new contract is absent**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml commands::todos`

Expected: FAIL until the board commands are registered and callable.

- [ ] **Step 3: Add the commands and frontend service functions**

Add these Tauri commands, use `with_sync` for moves so the overlay stays synchronized, and register both in `generate_handler!`:

```rust
#[tauri::command]
pub fn list_kanban_todos(state: State<'_, Mutex<Connection>>) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todos::list_kanban(&conn).map_err(map_db_error)
}

#[tauri::command]
pub fn move_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    input: MoveTodoInput,
) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(&app, &conn, todos::move_to_status(&conn, input.todo_id, &input.status, &input.ordered_todo_ids))
}
```

Add matching service functions:

```javascript
export const listKanbanTodos = () => invoke("list_kanban_todos");
export const moveTodo = (todoId, status, orderedTodoIds) =>
  invoke("move_todo", { input: { todoId, status, orderedTodoIds } });
```

- [ ] **Step 4: Run command and frontend tests**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml commands::todos`

Run: `rtk npm test`

Expected: PASS.

- [ ] **Step 5: Commit the board API**

```bash
rtk git add src-tauri/src/commands/todos.rs src-tauri/src/lib.rs src/js/services/todos.js
rtk git commit -m "feat: expose todo kanban commands"
```

### Task 4: Extend the Todo dashboard report from canonical board data

**Files:**
- Modify: `src-tauri/src/models/todo.rs`
- Modify: `src-tauri/src/db/todo_overview.rs`

- [ ] **Step 1: Add a failing report test with mixed workflow and priorities**

Seed four todos: backlog/high, todo/medium, in_progress/high, and done/low. Assert:

```rust
assert_eq!(report.open_total, 3);
assert_eq!(report.in_progress_total, 1);
assert_eq!(report.high_priority_open, 2);
assert_eq!(report.status_counts.in_progress, 1);
```

- [ ] **Step 2: Run the report test to verify it fails**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml todo_overview::tests::build_reports_workflow_and_priority_totals`

Expected: FAIL because the report has no current-work fields.

- [ ] **Step 3: Add report fields and SQL aggregates**

Define serializable DTOs:

```rust
pub struct TodoStatusCounts { pub backlog: u32, pub todo: u32, pub in_progress: u32, pub done: u32 }

pub struct TodoOverviewReport {
    // existing fields
    pub open_total: u32,
    pub in_progress_total: u32,
    pub high_priority_open: u32,
    pub status_counts: TodoStatusCounts,
}
```

In `todo_overview::build`, query `todos` once for non-cancelled workflow counts and once for `priority = 'high' AND status IN ('backlog','todo','in_progress')`. Preserve all existing assignment-based metrics, streak, and time-log calculations.

- [ ] **Step 4: Run report and Rust test suites**

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml todo_overview::tests`

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml`

Expected: PASS.

- [ ] **Step 5: Commit report changes**

```bash
rtk git add src-tauri/src/models/todo.rs src-tauri/src/db/todo_overview.rs
rtk git commit -m "feat: report todo workflow health"
```

### Task 5: Add pure frontend board state helpers with tests

**Files:**
- Create: `src/js/components/todo-kanban-state.js`
- Create: `src/js/components/todo-kanban-state.test.js`

- [ ] **Step 1: Write failing Node tests for grouping and time scopes**

```javascript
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
```

- [ ] **Step 2: Run the new test file to verify it fails**

Run: `rtk node --test src/js/components/todo-kanban-state.test.js`

Expected: FAIL because the helpers do not exist.

- [ ] **Step 3: Implement deterministic board state helpers**

Export these constants and functions:

```javascript
export const KANBAN_STATUSES = ["backlog", "todo", "in_progress", "done"];
export function groupTodosByStatus(todos) { /* initialize all four arrays, ignore cancelled, sort numeric boardSortOrder */ }
export function filterTodosByScope(todos, scope, today) { /* all, exact today, inclusive 7-day local range */ }
export function matchesTodoQuery(todo, query) { /* case-insensitive title and notes match */ }
```

For `week`, derive the end date by adding six calendar days to `today` at noon, matching the project's date-handling convention.

- [ ] **Step 4: Run the frontend test suite**

Run: `rtk npm test`

Expected: PASS with the existing formatter tests and the new Kanban state tests.

- [ ] **Step 5: Commit the pure helpers**

```bash
rtk git add src/js/components/todo-kanban-state.js src/js/components/todo-kanban-state.test.js
rtk git commit -m "feat: add todo kanban state helpers"
```

### Task 6: Build reusable Kanban lanes and task cards

**Files:**
- Create: `src/js/components/todo-kanban.js`
- Modify: `src/index.html`
- Modify: `package.json`
- Modify: `package-lock.json`
- Create: `src/assets/lucide.min.js`

- [ ] **Step 1: Add a local Lucide browser bundle**

Install the dependency and copy its UMD distribution into the shipped `src/assets` directory so the unbundled Tauri frontend has no runtime network dependency:

```bash
rtk npm install lucide
rtk powershell -NoProfile -Command "Copy-Item 'node_modules/lucide/dist/umd/lucide.min.js' 'src/assets/lucide.min.js'"
```

Load it before `js/main.js` in `src/index.html`:

```html
<script src="/assets/lucide.min.js"></script>
<script type="module" src="/js/main.js"></script>
```

- [ ] **Step 2: Implement the component contract**

Export `renderKanbanBoard({ groups, onMove, onComplete, onEdit, onDelete, onCreateInStatus })`. It creates four lane elements from `KANBAN_STATUSES`, each with `data-status`, title, count, an icon-only add button, a list, and an empty state. Cards use `data-todo-id`, show priority and schedule metadata, and expose icon-only complete/edit/delete controls with `title` and `aria-label`.

Use the native drag events with this stable move payload:

```javascript
card.addEventListener("dragstart", (event) => {
  event.dataTransfer.setData("text/todo-id", String(todo.id));
  event.dataTransfer.effectAllowed = "move";
});

lane.addEventListener("drop", async (event) => {
  const todoId = Number(event.dataTransfer.getData("text/todo-id"));
  const orderedTodoIds = [...list.querySelectorAll("[data-todo-id]")]
    .map((node) => Number(node.dataset.todoId))
    .filter((id) => id !== todoId);
  orderedTodoIds.splice(dropIndex(event, list), 0, todoId);
  await onMove(todoId, status, orderedTodoIds);
});
```

Show a lane-level saving state while `onMove` resolves and call `window.lucide.createIcons()` after the DOM is attached.

- [ ] **Step 3: Add responsive and interaction styles**

Replace only the old `.todo-board__grid`, `.todo-day*`, and `.todo-card*` section with `.todo-kanban*` styles. Use `grid-auto-columns: minmax(252px, 1fr)`, `overflow-x: auto`, 6-8px radii, fixed card metadata rows, priority accent classes, and `:focus-visible` outlines. At `max-width: 720px`, use a status tab strip and render the active lane at full width.

- [ ] **Step 4: Verify that static assets and existing tests still load**

Run: `rtk npm test`

Expected: PASS.

- [ ] **Step 5: Commit Kanban primitives and icons**

```bash
rtk git add src/js/components/todo-kanban.js src/assets/lucide.min.js src/index.html package.json package-lock.json src/styles/views.css
rtk git commit -m "feat: add reusable kanban board components"
```

### Task 7: Compose the redesigned Todo Board

**Files:**
- Modify: `src/js/views/todo-board-view.js`
- Modify: `src/styles/views.css`

- [ ] **Step 1: Replace date-lane data loading with a single canonical board reload**

Replace the `listInboxTodos` plus seven `listTodosForDate` requests with:

```javascript
const todos = await listKanbanTodos();
const searched = todos.filter((todo) => matchesTodoQuery(todo, query));
const visible = filterTodosByScope(searched, scope, todayIso());
const groups = groupTodosByStatus(visible);
```

Keep the existing `isCurrent()` checks before and after the asynchronous read. Do not remove schedule, overlay pin, edit, delete, complete, or reopen features; route them through the new card handlers.

- [ ] **Step 2: Implement quick-add and task editing against the new fields**

The board-level quick input always sends `{ title, notes: null }` and receives default `backlog/medium`. The per-lane add control creates the todo then calls `moveTodo(created.id, status, [created.id, ...groups[status].map((todo) => todo.id)])` for all lanes other than backlog. Extend the edit modal with a semantic priority `<select>` that sends:

```javascript
await updateTodo(todo.id, {
  title: titleInput.value.trim(),
  notes: notesInput.value.trim(),
  priority: priorityInput.value,
});
```

- [ ] **Step 3: Wire drag moves, search, scope filters, and board navigation**

Set `onMove` to call `moveTodo`, then reload on success or reload and show `showError(err.message)` on failure. Use a segmented control for `Hom nay`, `Tuan nay`, and `Tat ca`; update only local view state and rerender from the cached/reloaded canonical list. Keep the Dashboard navigation and the overlay pin control, but replace text-only utility buttons with Lucide icon buttons and tooltips.

- [ ] **Step 4: Verify the board behavior in the Tauri dev app**

Run: `rtk npm run tauri dev`

Verify manually: create in backlog; create in `Dang lam`; drag across lanes; reorder within a lane; complete and reopen an unscheduled task; change priority; search title/notes; apply all three scopes; pin/unpin overlay; resize below 720px. Expected: all changes persist after app restart and no card or toolbar text overlaps.

- [ ] **Step 5: Commit the composed board**

```bash
rtk git add src/js/views/todo-board-view.js src/styles/views.css
rtk git commit -m "feat: redesign todo board as kanban"
```

### Task 8: Redesign the Todo Dashboard from workflow aggregates

**Files:**
- Modify: `src/js/views/todo-dashboard-view.js`
- Modify: `src/styles/views.css`

- [ ] **Step 1: Replace the six legacy stat cards with four current-work metrics**

Render `Hoan thanh hom nay`, `Viec dang mo`, `Dang lam`, and `Ty le hoan thanh`. Calculate rate defensively:

```javascript
const completionRate = report.scheduledToday > 0
  ? Math.round((report.completedToday / report.scheduledToday) * 100)
  : 0;
```

- [ ] **Step 2: Add dashboard panels using the same card language as the board**

Add a weekly throughput Chart.js bar chart from `dailyCompletionWeek`, a four-row workflow distribution from `statusCounts`, and a priority-health panel that displays `highPriorityOpen`. The priority-health action calls `navigate(todoBoardPath())`; it must not claim to apply a filter that is not encoded in the route.

Keep the streak and tracked-time values as a compact secondary panel. Use Lucide icons for navigation/actions, accessible labels, 6-8px radii, and no nested decorative cards.

- [ ] **Step 3: Add responsive dashboard CSS and verify it visually**

Use a two-column dashboard grid above 900px and a single column below it. Give the chart a stable `min-height` and make its canvas responsive. Confirm light and dark themes, normal desktop width, and a 720px-wide window do not produce overflow or overlapping text.

- [ ] **Step 4: Run automated checks**

Run: `rtk npm test`

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml`

Expected: PASS.

- [ ] **Step 5: Commit the dashboard refresh**

```bash
rtk git add src/js/views/todo-dashboard-view.js src/styles/views.css
rtk git commit -m "feat: refresh todo dashboard workflow view"
```

### Task 9: End-to-end regression verification and documentation

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Document the user-visible workflow**

Add a concise Todo section: the four board states, the three priorities, that scheduling is separate from status, and that existing open tasks migrate to Backlog with Medium priority. Do not document implementation internals or keyboard shortcut marketing copy.

- [ ] **Step 2: Run the full verification set**

Run: `rtk npm test`

Run: `rtk cargo test --manifest-path src-tauri/Cargo.toml`

Run: `rtk cargo fmt --manifest-path src-tauri/Cargo.toml --check`

Run: `rtk git diff --check`

Expected: all commands exit 0.

- [ ] **Step 3: Run the final manual regression checklist**

Verify: legacy database migration keeps todos and assignments; existing overlay only lists planned open work; deleting an unscheduled todo still hard-deletes it; deleting a scheduled/history todo still preserves history; Todo Board and Dashboard route from the sidebar; all board filters recover after an API error; theme changes preserve semantic priority colors.

- [ ] **Step 4: Commit documentation and any verification fixes**

```bash
rtk git add README.md
rtk git commit -m "docs: explain todo kanban workflow"
```

## Self-Review

- Spec coverage: Tasks 1-4 cover persisted workflow, migration, overlay compatibility, API, and report data. Tasks 5-7 cover responsive Kanban rendering, search, scopes, card actions, drag/drop, and priority editing. Task 8 covers the synchronized dashboard. Task 9 covers documentation and full regression checks.
- Placeholder scan: no deferred requirements or undefined implementation decisions remain; each action names its files, behavior, and validation command.
- Type consistency: frontend uses camelCase wire names (`todoId`, `orderedTodoIds`, `boardSortOrder`, `statusCounts`); Rust uses the corresponding snake_case DTO fields with `#[serde(rename_all = "camelCase")]`.
