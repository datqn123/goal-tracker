# Three-status Vertical Todo Board Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove the Backlog workflow state and deliver a vertically stacked Todo board with durable three-status drag-and-drop ordering.

**Architecture:** The SQLite schema migration is the compatibility boundary: it rebuilds any `todos` table whose status constraint still permits `open` or `backlog`, maps legacy values to `todo`, and rewrites each lane into a deterministic `0..n-1` sequence while preserving assignment foreign keys. The Rust Todo layer remains the source of truth for legal transitions, completion side effects, and canonical reloaded order. The vanilla-JS board renders the same three statuses as full-width vertical lanes; it sends a complete destination-lane order after each native drag-and-drop operation and reloads canonical data after success or failure.

**Tech Stack:** Tauri 2, Rust 2021, rusqlite/SQLite, vanilla ES modules, Node's built-in test runner, CSS design tokens.

---

## File structure and responsibilities

- Modify: `src-tauri/src/db/schema.rs` — create the three-status schema and safely rebuild both old `open` and current Backlog tables.
- Modify: `src-tauri/src/db/todos.rs` — restrict workflow logic to `todo|in_progress|done`, preserve transition side effects, and update Rust unit tests.
- Modify: `src-tauri/src/db/todo_assignments.rs` — update overlay fixture semantics now that a new Todo is immediately active.
- Modify: `src-tauri/src/db/todo_overview.rs` — remove Backlog counts and aggregate only active visible statuses.
- Modify: `src-tauri/src/models/todo.rs` — remove the Backlog field from the serialized status-count DTO.
- Modify: `src-tauri/src/commands/todos.rs` — assert public move requests reject `backlog` without changing persisted state.
- Modify: `src/js/components/todo-kanban-state.js` and `src/js/components/todo-kanban-state.test.js` — define the three frontend lanes and deterministic grouping.
- Modify: `src/js/components/todo-kanban.js` — render vertical lanes only, retaining accessible controls and native drag payloads.
- Modify: `src/js/views/todo-board-view.js` — create into `todo` by default and retain hidden cards when submitting a filtered destination order.
- Modify: `src/js/views/todo-dashboard-view.js` and `src/styles/views.css` — remove Backlog reporting and horizontal/tabbed board styling; make lane headers sticky.
- Modify: `README.md` — document the three statuses and migration destination. The prior Kanban spec already contains its required supersession notice; do not restore its obsolete four-status decisions.

### Task 1: Lock the new schema and migration contracts with Rust tests

**Files:**
- Modify: `src-tauri/src/db/schema.rs:18-105, 218-320`

- [ ] **Step 1: Add a failing current-Kanban migration fixture with colliding sort values, an assignment, and a time log**

Add a test that creates the old four-status schema, inserts two `todo` rows, two `backlog` rows and one `done` row (including tied `board_sort_order` values), creates an assignment for one Backlog row, and inserts one `todo_time_logs` row for the other Backlog row. Assert the status sequence/order and both dependent foreign keys after `init`:

```rust
assert_eq!(rows, vec![
    ("todo", "Existing todo A", 0_i64),
    ("todo", "Existing todo B", 1_i64),
    ("todo", "Migrated backlog A", 2_i64),
    ("todo", "Migrated backlog B", 3_i64),
    ("done", "Done", 0_i64),
]);
assert_eq!(assignment_todo_id, migrated_backlog_a_id);
assert_eq!(time_log_todo_id, migrated_backlog_b_id);
assert_eq!(foreign_key_violations, 0);
```

- [ ] **Step 2: Run the migration test to verify it fails under the Backlog schema**

Run: `rtk cargo test init_migrates_backlog_schema_and_renumbers_lanes --manifest-path src-tauri/Cargo.toml`

Expected: FAIL because `is_legacy_todo_schema` only detects `'open'`, so the Backlog table is not rebuilt.

- [ ] **Step 3: Update both existing `open` migration tests, not only the status fixture**

In `init_migrates_legacy_todo_statuses_and_priority`, change the migrated active status expectation from `backlog` to `todo`. In the separately named `init_preserves_assignments_across_legacy_todo_rebuild`, change `assert_eq!(status, "backlog")` to `assert_eq!(status, "todo")`, add a `todo_time_logs` fixture for the migrated row, and assert both the assignment and time-log `todo_id` retain ID `1`. Keep the assertions that copied rows receive `priority = "medium"`, lane order `0`, original ID/notes/timestamps, and an empty `pragma_foreign_key_check`.

```rust
assert_eq!(rows, vec![
    (1_i64, "todo".to_owned(), "medium".to_owned(), 0_i64),
    (2_i64, "done".to_owned(), "medium".to_owned(), 0_i64),
]);
assert_eq!(fk_violations, 0);
assert_eq!(time_log_todo_id, 1);
```

- [ ] **Step 4: Add a retry-safety fixture for the temporary order table**

Before calling `init` on an old Backlog-schema connection, create a stale `temp.todo_migration_order` with an arbitrary row. Assert `init` completes and the migrated rows have the expected contiguous order. This proves the initial `DROP TABLE IF EXISTS temp.todo_migration_order` protects a retry using the same SQLite connection.

```rust
conn.execute_batch("CREATE TEMP TABLE todo_migration_order (id INTEGER); INSERT INTO todo_migration_order VALUES (999);").unwrap();
init(&conn).unwrap();
let orders: Vec<(i64, i64)> = conn
    .prepare("SELECT id, board_sort_order FROM todos WHERE status = 'todo' ORDER BY board_sort_order")
    .unwrap()
    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
    .unwrap()
    .map(Result::unwrap)
    .collect();
assert_eq!(orders, vec![(1, 0), (2, 1)]);
```

- [ ] **Step 5: Commit the failing migration-contract tests**

```bash
git add src-tauri/src/db/schema.rs
git commit -m "test: define three-status todo migration contracts"
```

### Task 2: Rebuild old Todo tables atomically into the three-status schema

**Files:**
- Modify: `src-tauri/src/db/schema.rs:18-105`

- [ ] **Step 1: Change fresh schema defaults and the rebuild detector**

Replace every new-table status constraint/default with:

```sql
status TEXT NOT NULL
  CHECK(status IN ('todo','in_progress','done','cancelled'))
  DEFAULT 'todo'
```

Make `is_legacy_todo_schema` return true whenever `sqlite_master.sql` contains either legacy literal:

```rust
Ok(sql.is_some_and(|sql| sql.contains("'open'") || sql.contains("'backlog'")))
```

- [ ] **Step 2: Implement the complete one-transaction rebuild, including snapshot and renumbering**

Determine `has_priority` and `has_board_sort_order` before changing `foreign_keys`. Then use this exact control flow in `migrate_legacy_todos`; every statement from the order snapshot through temporary-table cleanup is issued through `tx`, so a failure cannot leave a swapped table or a surviving migration order table:

```rust
fn migrate_legacy_todos(conn: &Connection) -> DbResult<()> {
    let priority_expr = if has_column(conn, "todos", "priority")? {
        "COALESCE(priority, 'medium')"
    } else {
        "'medium'"
    };
    let sort_expr = if has_column(conn, "todos", "board_sort_order")? {
        "COALESCE(board_sort_order, 0)"
    } else {
        "0"
    };
    let snapshot_sql = format!(
        "DROP TABLE IF EXISTS temp.todo_migration_order;
         CREATE TEMP TABLE todo_migration_order AS
         SELECT id,
                CASE WHEN status IN ('open','backlog') THEN 'todo' ELSE status END AS destination_status,
                CASE WHEN status IN ('open','backlog') THEN 1 ELSE 0 END AS legacy_group,
                {sort_expr} AS saved_sort
         FROM todos"
    );
    let copy_sql = format!(
        "INSERT INTO todos_next (id, title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
         SELECT id, title, notes,
                CASE WHEN status IN ('open','backlog') THEN 'todo' ELSE status END,
                {priority_expr}, 0, created_at, completed_at, updated_at
         FROM todos"
    );

    conn.pragma_update(None, "foreign_keys", false)?;
    let migration_result = (|| -> DbResult<()> {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(&snapshot_sql)?;
        tx.execute_batch(
            "CREATE TABLE todos_next (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('todo','in_progress','done','cancelled')) DEFAULT 'todo',
                priority TEXT NOT NULL CHECK(priority IN ('high','medium','low')) DEFAULT 'medium',
                board_sort_order INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                updated_at TEXT NOT NULL
            );",
        )?;
        tx.execute(&copy_sql, [])?;
        tx.execute_batch(
            "DROP TABLE todos;
             ALTER TABLE todos_next RENAME TO todos;
             CREATE INDEX idx_todos_status_order ON todos(status, board_sort_order);
             CREATE INDEX idx_todos_priority ON todos(priority);
             WITH numbered AS (
                 SELECT id,
                        ROW_NUMBER() OVER (
                            PARTITION BY destination_status
                            ORDER BY legacy_group, saved_sort, id
                        ) - 1 AS new_sort_order
                 FROM todo_migration_order
             )
             UPDATE todos
             SET board_sort_order = (
                 SELECT new_sort_order FROM numbered WHERE numbered.id = todos.id
             );
             DROP TABLE temp.todo_migration_order;",
        )?;
        let violations: i64 = tx.query_row(
            "SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| row.get(0),
        )?;
        if violations != 0 {
            return Err(DbError::Logic("Todo migration produced foreign-key violations".into()));
        }
        tx.commit()?;
        Ok(())
    })();

    let restore_result = conn.pragma_update(None, "foreign_keys", true);
    if let Err(error) = migration_result {
        restore_result?;
        return Err(error);
    }
    restore_result?;
    let violations: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| row.get(0),
    )?;
    if violations != 0 {
        return Err(DbError::Logic("Todo migration foreign-key check failed after commit".into()));
    }
    Ok(())
}
```

Import `DbError` alongside `DbResult`. The explicit `DROP TABLE IF EXISTS temp.todo_migration_order` makes a retry on the same connection safe; the final drop remains inside the transaction so it is also rolled back with every other migration statement. Retain `ensure_todo_columns_and_indexes` only for already-three-status databases.

- [ ] **Step 3: Run the focused migration tests**

Run: `rtk cargo test schema::tests --manifest-path src-tauri/Cargo.toml`

Expected: PASS, including both `open` and `backlog` rebuild paths, stable `0..n-1` lane ordering, preserved assignment/time-log foreign keys, zero FK violations before and after commit, and safe retry after an interrupted migration attempt.

- [ ] **Step 4: Commit the schema migration**

```bash
git add src-tauri/src/db/schema.rs
git commit -m "feat: migrate todos to three workflow statuses"
```

### Task 3: Restrict Todo workflows and preserve transition side effects

**Files:**
- Modify: `src-tauri/src/db/todos.rs:11-350, 560-760`
- Modify: `src-tauri/src/commands/todos.rs:286-305`
- Modify: `src-tauri/src/db/todo_assignments.rs:292-340`

- [ ] **Step 1: Write failing state-transition tests**

Update the default/reopen assertions and test both forbidden public destinations in the existing invalid-status test:

```rust
assert_eq!(inserted.status, "todo");
assert_eq!(reopened.status, "todo");
for invalid_status in ["cancelled", "backlog"] {
    let status_err = move_to_status(&conn, id, invalid_status, &[id]).unwrap_err();
    assert!(matches!(status_err, DbError::Logic(_)));
    assert_eq!(get_by_id(&conn, id).unwrap().status, "todo");
}
```

Keep the existing scheduled drag-to-done-and-back test; it must still prove that drag to `done` stamps `completed_at` and completes a pending current assignment, while drag out clears completion and current assignment. Change the overlay fixture to create one default `todo` and one `in_progress` task, then expect both IDs without a Backlog exclusion.

- [ ] **Step 2: Run the focused Rust tests to verify failure**

Run: `rtk cargo test todo --manifest-path src-tauri/Cargo.toml`

Expected: FAIL at assertions expecting default/reopened status `todo` and rejection of `backlog`.

- [ ] **Step 3: Replace every operational Backlog status reference**

Make these exact behavioral changes in `todos.rs`:

```rust
fn is_active_status(status: &str) -> bool {
    matches!(status, "todo" | "in_progress")
}

pub fn validate_status(status: &str) -> DbResult<()> {
    match status {
        "todo" | "in_progress" | "done" => Ok(()),
        _ => Err(DbError::Logic("Trạng thái workflow không hợp lệ".into())),
    }
}
```

Insert and reopen at the end of the `todo` lane, list inbox only `todo` and `in_progress`, and list Kanban in `todo`, `in_progress`, `done` order:

```sql
SELECT COALESCE(MAX(board_sort_order), -1) FROM todos WHERE status = 'todo';
INSERT INTO todos (title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
VALUES (?1, ?2, 'todo', 'medium', ?3, ?4, NULL, ?4);
WHERE t.status IN ('todo', 'in_progress')
WHEN 'todo' THEN 0
WHEN 'in_progress' THEN 1
WHEN 'done' THEN 2
```

Set `reopen_flow` to `status = 'todo'`, clear `completed_at`, append to that lane, and retain its current-assignment removal. Keep `move_to_status` transactional: validate the destination, update status, run the existing done/reopen assignment effects, validate every supplied ID is now in the destination lane, enumerate it from zero, commit, then return `list_kanban(conn)`. Update the completion error message to name only `todo/in_progress`.

- [ ] **Step 4: Make command and assignment tests use the new default**

In `commands/todos.rs`, replace the single `cancelled` case with this loop in `move_to_status_rejects_invalid_destination_without_changing_todo`:

```rust
for invalid_status in ["cancelled", "backlog"] {
    let err = todos::move_to_status(&conn, id, invalid_status, &[id])
        .map_err(map_db_error)
        .unwrap_err();
    assert!(err.contains("Trạng thái workflow không hợp lệ"));
    assert_eq!(todos::get_by_id(&conn, id).unwrap().status, "todo");
}
```

In `todo_assignments.rs`, rename the overlay test to describe default Todo plus in-progress work and remove the obsolete Backlog fixture.

- [ ] **Step 5: Run focused backend tests and commit**

Run: `rtk cargo test todo --manifest-path src-tauri/Cargo.toml`

Expected: PASS for Todo DB, command, assignment, and overview-related tests.

```bash
git add src-tauri/src/db/todos.rs src-tauri/src/commands/todos.rs src-tauri/src/db/todo_assignments.rs
git commit -m "feat: enforce three-status todo workflow"
```

### Task 4: Remove Backlog from overview DTOs and dashboard aggregates

**Files:**
- Modify: `src-tauri/src/models/todo.rs:78-83`
- Modify: `src-tauri/src/db/todo_overview.rs:47-125, 150-240`

- [ ] **Step 1: Write the failing overview fixture for three statuses**

Create a high-priority default Todo, one medium `in_progress`, and one low `done`; assert the report has no Backlog field and counts only unfinished displayed states:

```rust
assert_eq!(report.open_total, 2);
assert_eq!(report.in_progress_total, 1);
assert_eq!(report.high_priority_open, 1);
assert_eq!(report.status_counts.todo, 1);
assert_eq!(report.status_counts.in_progress, 1);
assert_eq!(report.status_counts.done, 1);
```

- [ ] **Step 2: Implement the DTO and SQL changes**

Remove `pub backlog: u32` from `TodoStatusCounts`, remove its initializer/match arm, calculate open total as below, and use the same set in the high-priority query:

```rust
let open_total = status_counts.todo + status_counts.in_progress;

"SELECT COUNT(*) FROM todos
 WHERE priority = 'high' AND status IN ('todo', 'in_progress')"
```

Adjust the fixture so it no longer moves a newly inserted task from Backlog to Todo.

- [ ] **Step 3: Run the overview tests and commit**

Run: `rtk cargo test todo_overview::tests --manifest-path src-tauri/Cargo.toml`

Expected: PASS with serialized `statusCounts` containing `todo`, `inProgress`, and `done` only.

```bash
git add src-tauri/src/models/todo.rs src-tauri/src/db/todo_overview.rs
git commit -m "feat: remove backlog from todo overview"
```

### Task 5: Define the three-lane frontend state contract

**Files:**
- Modify: `src/js/components/todo-kanban-state.js:1-19`
- Modify: `src/js/components/todo-kanban-state.test.js:1-18`

- [ ] **Step 1: Add a failing grouping test that excludes Backlog and resolves sort ties by ID**

```js
const groups = groupTodosByStatus([
  { id: 4, status: "backlog", boardSortOrder: 0 },
  { id: 3, status: "todo", boardSortOrder: 1 },
  { id: 1, status: "todo", boardSortOrder: 0 },
  { id: 2, status: "todo", boardSortOrder: 0 },
]);
assert.deepEqual(Object.keys(groups), ["todo", "in_progress", "done"]);
assert.deepEqual(groups.todo.map((todo) => todo.id), [1, 2, 3]);
```

- [ ] **Step 2: Run the state test to verify it fails**

Run: `rtk npm test -- --test-name-pattern "groups every visible status"`

Expected: FAIL because the group object still includes `backlog` and ties rely only on sort order.

- [ ] **Step 3: Implement the shared status list and deterministic comparator**

```js
export const KANBAN_STATUSES = ["todo", "in_progress", "done"];

groups[status].sort((a, b) =>
  Number(a.boardSortOrder) - Number(b.boardSortOrder) || Number(a.id) - Number(b.id),
);
```

Keep the existing scope and text-query helpers unchanged.

- [ ] **Step 4: Run the frontend unit test and commit**

Run: `rtk npm test -- --test-name-pattern "groups every visible status"`

Expected: PASS.

```bash
git add src/js/components/todo-kanban-state.js src/js/components/todo-kanban-state.test.js
git commit -m "feat: define three kanban status groups"
```

### Task 6: Render a vertically stacked board and keep drag order canonical

**Files:**
- Modify: `src/js/components/todo-kanban.js:4-296`
- Modify: `src/js/views/todo-board-view.js:255-360`
- Modify: `src/styles/views.css:550-788`

- [ ] **Step 1: Simplify the board renderer to three vertical lanes**

Delete the `backlog` title and the entire mobile tab state (`activeStatus`, `tabs`, `setActiveStatus`, tab button creation). Leave `renderLane`, its `text/todo-id` drag payload, `dropIndex`, saving state, accessible action titles, and `onMove(todoId, status, orderedTodoIds)` contract intact. The lane title map must be:

```js
const LANE_TITLES = {
  todo: "Cần làm",
  in_progress: "Đang làm",
  done: "Xong",
};
```

Append only the lane wrapper from `renderKanbanBoard`:

```js
const board = el("div", { className: "todo-kanban" });
const lanesWrap = el("div", { className: "todo-kanban__board" });
for (const status of KANBAN_STATUSES) {
  lanesWrap.append(renderLane(status, groups?.[status] ?? [], handlers));
}
board.append(lanesWrap);
```

- [ ] **Step 2: Create in the destination lane without any Backlog special case**

In `createInStatus`, `createTodo` already produces `todo`. Only call `moveTodo` when the requested lane differs from `todo`:

```js
if (status !== "todo") {
  const laneTodos = groupTodosByStatus(allTodos)[status] ?? [];
  await moveTodo(created.id, status, [created.id, ...laneTodos.map((todo) => todo.id)]);
}
```

Make `expandLaneOrder` use the same `(boardSortOrder, id)` contract as `groupTodosByStatus`, then append hidden destination-lane cards after the visible spine. The `onMove` `try/catch` must await `reload()` after both success and failure so optimistic drag UI never becomes authoritative:

```js
const othersInLane = allTodos
  .filter((todo) => todo.status === status && todo.id !== todoId)
  .sort((a, b) =>
    Number(a.boardSortOrder) - Number(b.boardSortOrder) || Number(a.id) - Number(b.id),
  )
  .map((todo) => todo.id);
```

- [ ] **Step 3: Replace horizontal/tab CSS with vertical sticky-lane CSS**

Delete `.todo-kanban__tabs`, all `.todo-kanban__tab*` rules, `.todo-kanban__status-dot--backlog`, horizontal `grid-auto-flow`, `grid-auto-columns`, `overflow-x`, and the narrow-screen rule that hides inactive lanes. Define the board and header as:

```css
.todo-kanban__board {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px;
  align-items: stretch;
}
.todo-kanban__lane {
  min-width: 0;
  min-height: 0;
}
.todo-kanban__lane-head {
  position: sticky;
  top: 0;
  z-index: 1;
  padding: 10px 0;
  background: var(--color-surface-container);
}
.todo-kanban__card-meta {
  grid-template-columns: minmax(0, 1fr) auto;
}
```

Remove the old `min-height: 280px` so three vertically stacked empty lanes do not create large dead areas. Retain the existing mobile rule that makes card actions visible, but do not add horizontal scrolling or a status-tab fallback at any breakpoint.

- [ ] **Step 4: Manually exercise the drag contract in the running app**

Run: `rtk npm run tauri -- dev`

Expected: all three full-width lanes appear in a single vertical document flow. Scroll through a long lane and confirm its sticky header remains below, never over, the app topbar. Drag a card within a lane and across every lane, reload the app after each move, and confirm status/order persist. With a search or scope filter active, drag one visible card and confirm hidden cards remain in the destination lane after reload. Drag to and from Xong and confirm completion/assignment behavior remains intact.

- [ ] **Step 5: Commit the board layout update**

```bash
git add src/js/components/todo-kanban.js src/js/views/todo-board-view.js src/styles/views.css
git commit -m "feat: stack todo board lanes vertically"
```

### Task 7: Remove Backlog from the Todo dashboard and documentation

**Files:**
- Modify: `src/js/views/todo-dashboard-view.js:9-14, 84-103`
- Modify: `README.md:9-22`
- Verify only: `docs/superpowers/specs/2026-07-10-todo-kanban-dashboard-design.md:1-5`

- [ ] **Step 1: Update dashboard status rows and open-work calculation**

```js
const STATUS_ROWS = [
  { key: "todo", label: "Cần làm" },
  { key: "inProgress", label: "Đang làm" },
  { key: "done", label: "Hoàn thành" },
];

const openTotal = (counts.todo ?? 0) + (counts.inProgress ?? 0);
```

Do not change the overload threshold, metric cards, charts, or priority health presentation.

- [ ] **Step 2: Replace the README workflow section**

Write exactly three workflow bullets: **Cần làm** (default/new work), **Đang làm**, and **Xong**. Preserve the three priority descriptions and schedule/status separation. State that upgrades map both historic `open` and `backlog` tasks to **Cần làm** while preserving their metadata and schedule history.

- [ ] **Step 3: Verify the obsolete Kanban spec remains explicitly superseded**

Run: `rtk rg -n "Đã được thay thế|three-status-vertical-todo-board-design" docs/superpowers/specs/2026-07-10-todo-kanban-dashboard-design.md`

Expected: PASS with the notice at the top. Do not duplicate or edit the obsolete implementation decisions.

- [ ] **Step 4: Commit dashboard and docs changes**

```bash
git add src/js/views/todo-dashboard-view.js README.md
git commit -m "docs: describe three-status todo workflow"
```

### Task 8: Run the acceptance suite and perform regression checks

**Files:**
- Verify: `src-tauri/src/db/schema.rs`
- Verify: `src-tauri/src/db/todos.rs`
- Verify: `src/js/components/todo-kanban-state.test.js`
- Verify: `src/js/components/todo-kanban.js`
- Verify: `src/styles/views.css`

- [ ] **Step 1: Run focused tests first**

```bash
rtk npm test -- --test-name-pattern "groups every visible status"
rtk cargo test schema::tests --manifest-path src-tauri/Cargo.toml
rtk cargo test todo --manifest-path src-tauri/Cargo.toml
```

Expected: all commands exit 0.

- [ ] **Step 2: Run complete automated validation**

```bash
rtk npm test
rtk cargo test --manifest-path src-tauri/Cargo.toml
rtk cargo fmt --check --manifest-path src-tauri/Cargo.toml
rtk git diff --check
rtk rg -n -i "\bbacklog\b" src src-tauri/src
```

Expected: the test, format, and diff commands exit 0. Review the final `rg` output: it may contain only legacy migration detection/mapping and migration fixtures in `src-tauri/src/db/schema.rs`, plus explicit `backlog`-rejection tests in `src-tauri/src/db/todos.rs` and `src-tauri/src/commands/todos.rs`; it must contain no board, dashboard, CSS, README, DTO, fresh-schema, or public status-acceptance reference.

- [ ] **Step 3: Perform acceptance-focused manual checks**

1. Start from a copied database whose `todos` constraint permits `backlog`; start the app and confirm original Todo cards precede migrated Backlog cards in Cần làm, all lane orders are contiguous, IDs/notes/priorities/completion timestamps remain intact, and `PRAGMA foreign_key_check` has no rows.
2. Repeat with a pre-Kanban `open` database missing `priority` and `board_sort_order`; confirm every migrated active card is Cần làm with Medium priority.
3. Create a card, reopen a completed card, and verify both land in Cần làm.
4. At desktop and narrow widths, scroll from Cần làm to Xong; confirm three lanes remain vertical, sticky headers stay below the topbar, empty lanes do not reserve 280px of dead space, text/actions do not overlap, and no board-level horizontal overflow or status tabs appear.
5. Search/filter the board, drag/reorder, restart the app, and confirm the persisted canonical status/order is unchanged.

## Plan self-review

- Spec coverage: Tasks 1-2 cover fresh schema, detection of both `open` and `backlog`, metadata/FK preservation for assignments and time logs, one-transaction rebuild/renumbering, retry-safe temp-table handling, and post-commit FK validation. Tasks 3-4 cover every workflow API/default/reopen/inbox/aggregate requirement and the completion/assignment side effects. Tasks 5-6 cover three frontend groups, vertical layout without dead space, topbar-safe sticky headers, native dragging, filtered hidden-card ordering with a shared tie-breaker, reload/error behavior, responsiveness, and accessibility preservation. Task 7 covers dashboard/docs and verifies the old spec's supersession notice. Task 8 maps directly to all stated automated and manual acceptance checks, including a constrained Backlog-reference audit.
- Placeholder scan: no incomplete markers, deferred implementation, or unspecified test steps are present.
- Type consistency: frontend status strings are `todo`, `in_progress`, `done`; Rust serializes `in_progress` as `inProgress`; `MoveTodoInput` and `moveTodo(todoId, status, orderedTodoIds)` remain unchanged end-to-end.
