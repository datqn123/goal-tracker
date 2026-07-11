# Todo Kanban and Dashboard Design

> **Đã được thay thế:** Quyết định về việc loại bỏ Backlog, migration trạng thái,
> thứ tự lane và layout board được quy định bởi
> `2026-07-11-three-status-vertical-todo-board-design.md`. Khi có mâu thuẫn,
> dùng đặc tả mới.

## Purpose

Replace the current date-column Todo Board with a focused Kanban workspace and refresh the Todo Dashboard with the same visual system. The result should make the next action, work in progress, priority, and completion trend readable at a glance.

## Scope

In scope:

- A four-column Todo Board: `Backlog`, `Can lam`, `Dang lam`, and `Hoan thanh`.
- Persisted workflow status and priority.
- Drag-and-drop between status columns and reordering within a column.
- A compact create flow, search, filter controls, and task-card actions.
- A Todo Dashboard rebuilt with the same color, typography, spacing, and card language.
- Migration of existing todos without losing title, notes, completion history, scheduling, or overlay behavior.

Out of scope:

- Team collaboration, assignees, comments, attachments, and recurring tasks.
- Replacing the goal, reading, or daily tick experiences.
- Changing the existing overlay beyond keeping it compatible with open planned work.

## Product Decisions

### Workflow and data model

`Todo.status` becomes the workflow source of truth with these values:

- `backlog`: captured but not yet committed to work.
- `todo`: ready to do.
- `in_progress`: actively being worked on.
- `done`: completed.

`Todo.priority` is a persisted enum: `high`, `medium`, or `low`; new todos default to `medium`. `schedule_date` remains a separate planning field rather than becoming a board column, so a task can be scheduled and still be in any open workflow state.

Migration rules:

- Existing `done` todos stay `done`.
- Existing open todos migrate to `backlog`.
- All existing todos receive priority `medium`.
- Existing assignments, sort order, time logs, completion timestamps, and overlay pin settings remain intact.

The backend exposes an atomic state-and-order update for drag-and-drop. It validates the status and priority enums, updates the moved todo, and stores the order for the destination column. Existing completion/reopen commands map to `done` and `backlog` respectively so existing callers remain valid during the transition.

### Board layout

The board uses a desktop-first, full-height workspace rather than a grid of dated panels.

- Header: `Cong viec`, a short context line, a search field, scope filters (`Hom nay`, `Tuan nay`, `Tat ca`), and an icon button for settings/overlay.
- Quick add: a persistent input at the top of the board creates into `Backlog`; each column also has a small add control that creates directly in that state.
- Columns: stable-width lanes with a status dot, title, task count, ordered task list, and clear drag-over state. The board scrolls horizontally when space is constrained instead of shrinking cards.
- Cards: title is dominant; priority is a small colored marker and label; scheduled date and a one-line note preview are secondary metadata. Completion, edit, schedule, and delete are icon actions shown on hover/focus with accessible labels.
- Empty columns show only a concise empty state and an add action, preserving the working surface rather than filling it with decorative panels.
- On narrow windows, only one lane is visible at a time through a status tab strip; the same filters and quick add remain reachable.

Visual direction:

- Use the app's existing design tokens and theme support, refreshed with neutral surfaces, stronger text contrast, restrained status colors, and at most 8px corner radii.
- Priority colors are semantic and reserved for small accents: high red/orange, medium amber, low teal/blue. Status colors remain distinct from priority.
- Use a consistent icon set for compact actions, with tooltips and keyboard-focus states. No text-filled utility buttons when an established icon communicates the action.

### Board interactions

- Dragging a card to another lane updates its workflow status and its order in the destination lane.
- Dragging inside a lane changes ordering only.
- Completing a card moves it to `Hoan thanh`; reopening moves it to `Backlog`.
- Priority, scheduled date, title, and note are edited through a focused task-detail modal. Priority can also be changed from a compact card menu.
- Search matches title and notes. Scope filters filter by `schedule_date` while keeping status lanes stable.
- Failures restore the previous rendered data after a reload and show the existing error toast. While a move is saving, the dragged card remains visibly busy to prevent duplicate actions.

### Dashboard refresh

The dashboard remains a reporting view, not a second board. It uses the same visual system as the Kanban workspace:

- A compact summary strip: completed today, open work, in-progress work, and completion rate.
- A primary weekly throughput chart with clear date labels and completion counts.
- A workflow distribution panel that shows current work by status and highlights in-progress overload.
- A priority health panel that highlights unfinished high-priority tasks and links back to the filtered board.
- Existing streak and time-tracking information stay available, presented as secondary insight rather than competing with current work.

## Architecture

- Frontend: split board rendering into status-lane, todo-card, quick-add, and filter helpers so DOM updates and drag behavior remain testable in isolation.
- Service layer: add API functions for updating workflow status, priority, and per-status ordering; retain compatibility wrappers for the current completion and reopen operations.
- Backend: extend the Todo model and schema, add migrations/backfill, validate new inputs in command handlers, and make state transitions transactional.
- Reports: extend the Todo overview report with open/in-progress totals and priority breakdowns needed by the dashboard; avoid computing these aggregates in the UI.

## Quality and Validation

- Unit-test status and priority validation, migration defaults, and the state-transition mapping.
- Add frontend tests for filter behavior and card/lane rendering states where the current test setup supports them.
- Manually verify drag between lanes, reordering, complete/reopen, priority edits, scope filtering, light/dark themes, and narrow-window layout.
- Run the frontend test suite and the Rust test suite before handoff.

## Acceptance Criteria

- Users can create, prioritize, search, filter, drag, reorder, complete, and reopen todos from the Kanban Board.
- Workflow status and priority persist after restart.
- Existing todos migrate without data loss and remain visible in an appropriate lane.
- The dashboard accurately reflects the same status and priority data used by the board.
- The board remains usable at desktop and narrow desktop window sizes without text overlap or unstable column/card dimensions.
