# Three-status vertical Todo board design

## Goal

Remove the Backlog workflow state from Todo. Existing Backlog tasks must become
`todo` (Cần làm), and a newly created task must start in that same state. The
Todo board must show only Cần làm, Đang làm, and Xong as vertically stacked
lanes with vertical page scrolling. Native drag-and-drop must move a task
between lanes and persist both its destination status and its position in that
lane.

## Scope

- Replace the persisted active workflow states `backlog | todo | in_progress |
  done` with `todo | in_progress | done`; `cancelled` remains an internal
  deletion state and never appears on the board.
- Migrate every existing `backlog` row to `todo` without changing task IDs,
  metadata, schedule assignments, or completion data.
- Make `todo` the default status for new tasks and the target status when a
  completed task is reopened.
- Render the three board lanes one below another, with no horizontal board
  scroll or status tabs.
- Preserve drag reordering inside a lane and drag moves across lanes.

Out of scope: changing task priority, schedule filtering/search semantics,
overlay behavior, task deletion, or adding a new drag-and-drop library.

## Data model and migration

SQLite cannot alter the `CHECK` constraint on `todos.status` in place. During
database initialization, inspect the `todos` table definition. Rebuild the
table whenever its status constraint still contains either `backlog` or the
older `open` value:

1. Temporarily disable foreign-key enforcement outside the rebuild
   transaction.
2. Create `todos_next` with status constraint
   `('todo', 'in_progress', 'done', 'cancelled')` and default `todo`.
3. Copy rows while mapping `backlog` and the legacy `open` value to `todo`;
   retain all other valid statuses and all existing fields.
4. Replace the table, recreate the existing status/priority indexes, and
   re-enable foreign keys.

The migration must preserve `todo_assignments` references and pass SQLite
foreign-key validation. Fresh databases create the new constraint and default
directly. Persistence validation, ordering queries, report aggregates, and DTO
contracts must use only the three visible statuses. Any existing Backlog count
in reports or documentation is removed.

## Board UI and interaction

`KANBAN_STATUSES` becomes `['todo', 'in_progress', 'done']`. The board renders
three full-width lane sections in that order, each with its title, count, add
control, empty state, and vertically ordered cards. The board container uses a
single vertical layout; the application content area provides vertical scrolling
for long boards. No horizontal lane strip or mobile status tabs remain.

Cards retain the existing native HTML drag payload (`text/todo-id`). A lane
accepts drops, computes the insertion position from the pointer location, and
sends the dragged task ID, destination status, and complete destination-lane
order to `moveTodo`. The backend transaction updates the task status, assigns
the supplied order, and applies the existing completion/reopen side effects:

- Drop into Xong: record completion and mark the current pending assignment
  done when one exists.
- Drop out of Xong: clear completion and restore the assignment behavior
  already used by reopening.
- Drop between Cần làm and Đang làm: change only board workflow state and
  ordering.

While the move is in flight, the destination lane indicates saving. After a
successful move, reload canonical board data. On failure, reload canonical data
to undo any transient drag state and show the API error. Filtered or searched
views must continue to preserve hidden cards' stored order when forming the
destination order.

## Accessibility and responsive behavior

Lane and card controls keep their existing accessible names. Drag-over and
saving states remain visually distinguishable. At every viewport width, lanes
remain stacked in one vertical sequence; the page scrolls vertically rather
than switching to tabs or horizontal overflow. Card metadata and actions must
not overlap at narrow widths.

## Tests and verification

Add or update tests before implementation to cover:

- Frontend grouping exposes exactly `todo`, `in_progress`, and `done`, sorted
  by stored board order.
- A fresh task defaults to `todo`; moving among all three valid destinations is
  accepted; `backlog` is rejected as an invalid move destination.
- Schema initialization migrates a table containing Backlog rows to `todo` and
  preserves assignment foreign keys; it also maps the historical `open` value
  to `todo`.
- Completion and reopen behavior remains correct when a task is dragged into
  and out of Xong.

Run the focused Node and Rust tests, then the full frontend suite, full Rust
suite, Rust formatting check, and `git diff --check`. Manually verify that new
tasks appear in Cần làm, all three lanes can be reached by vertical scrolling,
cross-lane drag changes status after restart, same-lane reordering persists,
and the layout remains usable at a narrow viewport.

## Acceptance criteria

1. Backlog is absent from new databases, migrated databases, API validation,
   board UI, reports, and Todo documentation.
2. Existing Backlog tasks appear under Cần làm after startup, with their linked
   scheduling data intact.
3. New tasks start in Cần làm.
4. Cần làm, Đang làm, and Xong are vertically stacked and are navigated with
   vertical scrolling only.
5. Dropping a card into another lane persists its new status and order; dropping
   within a lane persists its order.
