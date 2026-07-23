use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::db::{dates, reminders, todo_time_logs, todos, DbError, DbResult};
use crate::models::todo::{CreateTodoInput, Todo};

pub(crate) const REPORTABLE_DAY_ITEMS_CTE: &str = "WITH reportable_day_items AS (
         SELECT a.todo_id, a.schedule_date, a.state
         FROM todo_assignments a
         JOIN todos t ON t.id = a.todo_id
         WHERE a.state = 'done'
            OR (a.state = 'pending' AND t.status != 'cancelled')
         UNION ALL
         SELECT t.id, substr(t.completed_at, 1, 10), 'done'
         FROM todos t
         WHERE t.completed_at IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM todo_assignments a WHERE a.todo_id = t.id
           )
     )";

#[cfg(test)]
#[derive(Debug, Clone)]
pub struct AssignmentRow {
    pub id: i64,
    pub todo_id: i64,
    pub schedule_date: String,
    pub sort_order: i64,
    pub state: String,
    pub is_current: i64,
}

fn now_rfc3339() -> String {
    Local::now().to_rfc3339()
}

fn validate_date(date: &str) -> DbResult<()> {
    if chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
        return Err(DbError::Logic("Ngày không hợp lệ (YYYY-MM-DD)".into()));
    }
    Ok(())
}

fn map_joined_todo(row: &rusqlite::Row<'_>) -> rusqlite::Result<Todo> {
    todos::map_joined_select_row(row)
}

#[cfg(test)]
pub fn get(conn: &Connection, todo_id: i64, schedule_date: &str) -> DbResult<AssignmentRow> {
    conn.query_row(
        "SELECT id, todo_id, schedule_date, sort_order, state, is_current
         FROM todo_assignments WHERE todo_id = ?1 AND schedule_date = ?2",
        params![todo_id, schedule_date],
        |row| {
            Ok(AssignmentRow {
                id: row.get(0)?,
                todo_id: row.get(1)?,
                schedule_date: row.get(2)?,
                sort_order: row.get(3)?,
                state: row.get(4)?,
                is_current: row.get(5)?,
            })
        },
    )
    .map_err(Into::into)
}

fn next_sort_order(tx: &Transaction<'_>, date: &str) -> DbResult<i64> {
    let max_order: i64 = tx.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) FROM todo_assignments WHERE schedule_date = ?1",
        params![date],
        |row| row.get(0),
    )?;
    Ok(max_order + 1)
}

fn schedule_in_transaction(
    tx: &Transaction<'_>,
    todo_id: i64,
    date: &str,
    today_iso: &str,
) -> DbResult<()> {
    validate_date(date)?;
    let status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![todo_id],
        |row| row.get(0),
    )?;
    if status == "done" || status == "cancelled" {
        return Err(DbError::Logic(
            "Chỉ có thể xếp lịch cho Todo đang mở".into(),
        ));
    }

    let now = now_rfc3339();
    let current: Option<(i64, String, String)> = tx
        .query_row(
            "SELECT id, schedule_date, state FROM todo_assignments
             WHERE todo_id = ?1 AND is_current = 1",
            params![todo_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;

    // Already current on this date: only re-append sort order (no cancel).
    if let Some((assignment_id, schedule_date, state)) = &current {
        if schedule_date == date {
            if state == "done" {
                return Err(DbError::Logic(
                    "Ngày này đã hoàn thành assignment; reopen todo rồi schedule ngày khác".into(),
                ));
            }
            let next_order = next_sort_order(tx, date)?;
            tx.execute(
                "UPDATE todo_assignments
                 SET state = 'pending', is_current = 1, sort_order = ?1, updated_at = ?2
                 WHERE id = ?3",
                params![next_order, now, assignment_id],
            )?;
            return Ok(());
        }
    }

    let existing: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, state FROM todo_assignments WHERE todo_id = ?1 AND schedule_date = ?2",
            params![todo_id, date],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if existing.as_ref().is_some_and(|(_, state)| state == "done") {
        return Err(DbError::Logic(
            "Ngày này đã hoàn thành assignment; reopen todo rồi schedule ngày khác".into(),
        ));
    }

    if current.is_some() {
        clear_or_cancel_current_pending(tx, todo_id, today_iso, &now)?;
    }

    let next_order = next_sort_order(tx, date)?;
    if let Some((assignment_id, state)) = existing {
        if state == "cancelled" {
            tx.execute(
                "UPDATE todo_assignments
                 SET state = 'pending', is_current = 1, sort_order = ?1, updated_at = ?2
                 WHERE id = ?3",
                params![next_order, now, assignment_id],
            )?;
        } else {
            tx.execute(
                "UPDATE todo_assignments
                 SET state = 'pending', is_current = 1, sort_order = ?1, updated_at = ?2
                 WHERE id = ?3",
                params![next_order, now, assignment_id],
            )?;
        }
    } else {
        tx.execute(
            "INSERT INTO todo_assignments
             (todo_id, schedule_date, sort_order, state, is_current, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'pending', 1, ?4, ?4)",
            params![todo_id, date, next_order, now],
        )?;
    }
    Ok(())
}

/// Past pending stays for missed-day/streak; today/future pending is cancelled.
fn clear_or_cancel_current_pending(
    tx: &Transaction<'_>,
    todo_id: i64,
    today_iso: &str,
    now: &str,
) -> DbResult<()> {
    let current: Option<(i64, String, String)> = tx
        .query_row(
            "SELECT id, schedule_date, state FROM todo_assignments
             WHERE todo_id = ?1 AND is_current = 1",
            params![todo_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((assignment_id, schedule_date, state)) = current else {
        return Ok(());
    };
    if state == "pending" && schedule_date.as_str() >= today_iso {
        tx.execute(
            "UPDATE todo_assignments
             SET state = 'cancelled', is_current = 0, updated_at = ?1
             WHERE id = ?2",
            params![now, assignment_id],
        )?;
    } else {
        tx.execute(
            "UPDATE todo_assignments SET is_current = 0, updated_at = ?1 WHERE id = ?2",
            params![now, assignment_id],
        )?;
    }
    Ok(())
}

pub fn schedule(conn: &Connection, todo_id: i64, date: &str) -> DbResult<Todo> {
    let today_iso = dates::iso(dates::local_today());
    let tx = conn.unchecked_transaction()?;
    schedule_in_transaction(&tx, todo_id, date, &today_iso)?;
    if let Some(setting) = reminders::get_todo_reminder(&tx, todo_id)? {
        if setting.enabled {
            reminders::sync_todo_occurrence(
                &tx,
                todo_id,
                true,
                &setting.reminder_time,
                Some(date),
            )?;
        }
    }
    tx.commit()?;
    todos::get_by_id(conn, todo_id)
}

pub fn create_scheduled(conn: &Connection, input: &CreateTodoInput, date: &str) -> DbResult<Todo> {
    let today_iso = dates::iso(dates::local_today());
    let tx = conn.unchecked_transaction()?;
    let todo_id = todos::insert_in_transaction(&tx, input)?;
    schedule_in_transaction(&tx, todo_id, date, &today_iso)?;
    todos::apply_create_reminder(&tx, todo_id, input, date)?;
    tx.commit()?;
    todos::get_by_id(conn, todo_id)
}

/// Create scheduled todo and optionally place it into a kanban status in one transaction.
pub fn create_scheduled_with_status(
    conn: &Connection,
    input: &CreateTodoInput,
    date: &str,
    status: &str,
) -> DbResult<Todo> {
    todos::validate_status(status)?;
    let today_iso = dates::iso(dates::local_today());
    let tx = conn.unchecked_transaction()?;
    let todo_id = todos::insert_in_transaction(&tx, input)?;
    schedule_in_transaction(&tx, todo_id, date, &today_iso)?;
    if status != "todo" {
        let now = now_rfc3339();
        if status == "done" {
            tx.execute(
                "UPDATE todos SET status = 'done', completed_at = ?1, updated_at = ?1 WHERE id = ?2",
                params![now, todo_id],
            )?;
            tx.execute(
                "UPDATE todo_assignments SET state = 'done', updated_at = ?1
                 WHERE todo_id = ?2 AND is_current = 1 AND state = 'pending'",
                params![now, todo_id],
            )?;
        } else {
            tx.execute(
                "UPDATE todos SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![status, now, todo_id],
            )?;
        }
        // Prepend into lane (same as previous FE create-then-move).
        tx.execute(
            "UPDATE todos SET board_sort_order = board_sort_order + 1, updated_at = ?1
             WHERE status = ?2 AND id != ?3",
            params![now, status, todo_id],
        )?;
        tx.execute(
            "UPDATE todos SET board_sort_order = 0, updated_at = ?1 WHERE id = ?2",
            params![now, todo_id],
        )?;
    }
    // Reminder after status so done-create can still store setting; suppress if done.
    todos::apply_create_reminder(&tx, todo_id, input, date)?;
    if status == "done" {
        reminders::suppress_open_todo_occurrences(&tx, todo_id)?;
    }
    tx.commit()?;
    todos::get_by_id(conn, todo_id)
}

/// Update fields and optionally change schedule in one transaction.
/// `schedule_date`: `None` = no change; `Some(None)` = unschedule; `Some(Some(date))` = schedule.
pub fn update_with_schedule(
    conn: &Connection,
    todo_id: i64,
    input: &crate::models::todo::UpdateTodoInput,
    schedule_date: Option<Option<&str>>,
    today_iso: &str,
) -> DbResult<Todo> {
    let current = todos::get_by_id(conn, todo_id)?;
    let resulting_schedule: Option<String> = match schedule_date {
        None => current.schedule_date.clone(),
        Some(None) => None,
        Some(Some(date)) => Some(date.to_string()),
    };

    // Validate reminder against the resulting schedule before any write.
    {
        use crate::models::reminder::{
            reminder_update_requested, resolve_update_reminder, validate_todo_reminder,
        };
        if reminder_update_requested(input.reminder_enabled, &input.reminder_time) {
            let existing = reminders::get_todo_reminder(conn, todo_id)?;
            let (enabled, time) = resolve_update_reminder(
                existing.as_ref().map(|s| s.enabled),
                existing.as_ref().map(|s| s.reminder_time.as_str()),
                input.reminder_enabled,
                input.reminder_time.as_deref(),
            );
            validate_todo_reminder(enabled, &time, resulting_schedule.as_deref())
                .map_err(DbError::Logic)?;
        }
    }

    let tx = conn.unchecked_transaction()?;
    todos::update_title_notes_in_transaction(&tx, todo_id, input)?;
    match schedule_date {
        None => {}
        Some(None) => {
            let had_current: i64 = tx.query_row(
                "SELECT COUNT(*) FROM todo_assignments WHERE todo_id = ?1 AND is_current = 1",
                params![todo_id],
                |row| row.get(0),
            )?;
            if had_current == 0 {
                return Err(DbError::Logic("Todo không đang gắn ngày hiện tại".into()));
            }
            let now = now_rfc3339();
            clear_or_cancel_current_pending(&tx, todo_id, today_iso, &now)?;
            reminders::suppress_open_todo_occurrences(&tx, todo_id)?;
        }
        Some(Some(date)) => {
            schedule_in_transaction(&tx, todo_id, date, today_iso)?;
        }
    }
    todos::apply_update_reminder(&tx, todo_id, input, resulting_schedule.as_deref())?;
    tx.commit()?;
    todos::get_by_id(conn, todo_id)
}

pub fn unschedule(conn: &Connection, todo_id: i64, today_iso: &str) -> DbResult<()> {
    let tx = conn.unchecked_transaction()?;
    let status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![todo_id],
        |row| row.get(0),
    )?;
    if status == "done" {
        return Err(DbError::Logic("Todo đã Xong chỉ có thể bị xóa".into()));
    }
    let now = now_rfc3339();
    let had_current: i64 = tx.query_row(
        "SELECT COUNT(*) FROM todo_assignments WHERE todo_id = ?1 AND is_current = 1",
        params![todo_id],
        |row| row.get(0),
    )?;
    if had_current == 0 {
        return Err(DbError::Logic("Todo không đang gắn ngày hiện tại".into()));
    }
    clear_or_cancel_current_pending(&tx, todo_id, today_iso, &now)?;
    reminders::suppress_open_todo_occurrences(&tx, todo_id)?;
    tx.commit()?;
    Ok(())
}

/// Day-list sort order; used by unit tests (kanban reorder uses `board_sort_order`).
#[allow(dead_code)]
pub fn reorder(conn: &Connection, schedule_date: &str, todo_ids: &[i64]) -> DbResult<()> {
    validate_date(schedule_date)?;
    let tx = conn.unchecked_transaction()?;
    let now = now_rfc3339();
    for (idx, todo_id) in todo_ids.iter().enumerate() {
        let updated = tx.execute(
            "UPDATE todo_assignments SET sort_order = ?1, updated_at = ?2
             WHERE todo_id = ?3 AND schedule_date = ?4",
            params![idx as i64, now, todo_id, schedule_date],
        )?;
        if updated == 0 {
            return Err(DbError::Logic(format!(
                "Todo {todo_id} không thuộc ngày {schedule_date}"
            )));
        }
    }
    tx.commit()?;
    Ok(())
}

/// Pending assignments for a date; used by unit tests (UI uses `list_overlay_todos`).
#[allow(dead_code)]
pub fn list_overlay_today(conn: &Connection, date: &str) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {cols}
         FROM todo_assignments a
         JOIN todos t ON t.id = a.todo_id
         LEFT JOIN todo_reminders r ON r.todo_id = t.id
         WHERE a.schedule_date = ?1
           AND a.is_current = 1
           AND a.state = 'pending'
           AND t.status != 'cancelled'
         ORDER BY a.sort_order ASC, t.id ASC",
        cols = todos::TODO_SELECT_COLS
    ))?;
    let rows = stmt.query_map(params![date], map_joined_todo)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn list_overlay_todos(conn: &Connection) -> DbResult<Vec<Todo>> {
    let today = dates::iso(dates::local_today());
    let mut stmt = conn.prepare(&format!(
        "SELECT {cols}
         FROM todos t
         LEFT JOIN todo_assignments a ON a.todo_id = t.id AND a.is_current = 1
         LEFT JOIN todo_reminders r ON r.todo_id = t.id
         WHERE t.status IN ('todo', 'in_progress')
            OR (t.status = 'done' AND substr(t.completed_at, 1, 10) = ?1)
         ORDER BY CASE t.status
             WHEN 'todo' THEN 0
             WHEN 'in_progress' THEN 1
             ELSE 2
         END ASC,
         CASE WHEN t.status IN ('todo', 'in_progress') THEN t.board_sort_order END ASC,
         CASE WHEN t.status = 'done' THEN t.completed_at END ASC,
         t.id ASC",
        cols = todos::TODO_SELECT_COLS
    ))?;
    let rows = stmt.query_map(params![today], map_joined_todo)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    for todo in &mut out {
        todo.today_seconds = Some(todo_time_logs::sum_seconds_for_todo_on_date(
            conn, todo.id, &today,
        )?);
    }
    Ok(out)
}

/// Board slice for one schedule date; used by unit tests.
#[allow(dead_code)]
pub fn list_for_board_date(conn: &Connection, date: &str) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {cols}
         FROM todo_assignments a
         JOIN todos t ON t.id = a.todo_id
         LEFT JOIN todo_reminders r ON r.todo_id = t.id
         WHERE a.schedule_date = ?1
           AND (a.is_current = 1 OR a.state = 'done')
           AND a.state != 'cancelled'
           AND t.status != 'cancelled'
         ORDER BY a.sort_order ASC, t.id ASC",
        cols = todos::TODO_SELECT_COLS
    ))?;
    let rows = stmt.query_map(params![date], map_joined_todo)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todos};
    use crate::models::todo::CreateTodoInput;
    use std::path::Path;

    #[test]
    fn unschedule_cancels_today_or_future_pending() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        schedule(&conn, id, "2026-07-14").unwrap();
        unschedule(&conn, id, "2026-07-14").unwrap();
        let row = get(&conn, id, "2026-07-14").unwrap();
        assert_eq!(row.state, "cancelled");
        assert_eq!(row.is_current, 0);
    }

    #[test]
    fn reschedule_cancels_today_pending_on_old_date() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        // Force schedule/reschedule relative to a fixed "today" via schedule_in_transaction.
        let tx = conn.unchecked_transaction().unwrap();
        schedule_in_transaction(&tx, id, "2026-07-14", "2026-07-14").unwrap();
        schedule_in_transaction(&tx, id, "2026-07-21", "2026-07-14").unwrap();
        tx.commit().unwrap();

        let old = get(&conn, id, "2026-07-14").unwrap();
        assert_eq!(old.state, "cancelled");
        assert_eq!(old.is_current, 0);
        let cur = get(&conn, id, "2026-07-21").unwrap();
        assert_eq!(cur.state, "pending");
        assert_eq!(cur.is_current, 1);
    }

    #[test]
    fn move_keeps_previous_day_pending_obligation() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        schedule(&conn, id, "2026-07-09").unwrap();
        schedule(&conn, id, "2026-07-10").unwrap();
        let old = get(&conn, id, "2026-07-09").unwrap();
        assert_eq!(old.state, "pending");
        assert_eq!(old.is_current, 0);
        let cur = get(&conn, id, "2026-07-10").unwrap();
        assert_eq!(cur.state, "pending");
        assert_eq!(cur.is_current, 1);
    }

    #[test]
    fn reorder_overlay_today() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let a = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        let b = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "B".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        schedule(&conn, a, "2026-07-10").unwrap();
        schedule(&conn, b, "2026-07-10").unwrap();
        reorder(&conn, "2026-07-10", &[b, a]).unwrap();
        let list = list_overlay_today(&conn, "2026-07-10").unwrap();
        assert_eq!(list[0].id, b);
        assert_eq!(list[1].id, a);
    }

    #[test]
    fn overlay_lists_default_todo_and_in_progress_without_a_schedule() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let todo = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Todo".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        let in_progress = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "In progress".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();

        todos::move_to_status(&conn, in_progress, "in_progress", &[in_progress]).unwrap();

        let mut overlay = list_overlay_todos(&conn).unwrap();
        assert_eq!(
            overlay.iter().map(|item| item.id).collect::<Vec<_>>(),
            vec![todo, in_progress]
        );
        assert_eq!(overlay[0].today_seconds, Some(0));

        crate::db::todo_time_logs::add_duration(
            &conn,
            todo,
            &crate::db::dates::iso(crate::db::dates::local_today()),
            45,
            "2026-07-11T12:00:00+07:00",
        )
        .unwrap();
        overlay = list_overlay_todos(&conn).unwrap();
        let logged = overlay.iter().find(|item| item.id == todo).unwrap();
        assert_eq!(logged.today_seconds, Some(45));
    }

    #[test]
    fn overlay_lists_today_done_rows() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = dates::iso(dates::local_today());
        let yesterday = dates::iso(dates::local_today().pred_opt().unwrap());

        let insert = |title: &str| {
            todos::insert(
                &conn,
                &CreateTodoInput {
                    title: title.into(),
                    notes: None,
                    priority: None,
                    status: None,
                    reminder_enabled: None,
                    reminder_time: None,
                    estimated_duration_minutes: None,
                },
            )
            .unwrap()
        };

        let todo_a = insert("Todo A");
        let todo_b = insert("Todo B");
        let ip_a = insert("IP A");
        let ip_b = insert("IP B");
        let done_earlier = insert("Done earlier");
        let done_later = insert("Done later");
        let prior_done = insert("Prior done");
        let cancelled = insert("Cancelled");

        todos::move_to_status(&conn, ip_a, "in_progress", &[ip_a]).unwrap();
        todos::move_to_status(&conn, ip_b, "in_progress", &[ip_a, ip_b]).unwrap();

        crate::db::todo_time_logs::add_duration(
            &conn,
            done_earlier,
            &today,
            30,
            &format!("{today}T10:00:00+00:00"),
        )
        .unwrap();

        todos::complete_flow(&conn, done_later, &format!("{today}T15:00:00+00:00")).unwrap();
        todos::complete_flow(&conn, done_earlier, &format!("{today}T09:00:00+00:00")).unwrap();
        todos::complete_flow(&conn, prior_done, &format!("{yesterday}T12:00:00+00:00")).unwrap();
        todos::cancel_flow(&conn, cancelled, &today).unwrap();

        let overlay = list_overlay_todos(&conn).unwrap();
        let ids_for = |status: &str| {
            overlay
                .iter()
                .filter(|todo| todo.status == status)
                .map(|todo| todo.id)
                .collect::<Vec<_>>()
        };

        assert_eq!(ids_for("todo"), vec![todo_a, todo_b]);
        assert_eq!(ids_for("in_progress"), vec![ip_a, ip_b]);
        assert_eq!(ids_for("done"), vec![done_earlier, done_later]);
        assert!(!overlay.iter().any(|todo| todo.id == prior_done));
        assert!(!overlay.iter().any(|todo| todo.id == cancelled));

        let logged = overlay.iter().find(|todo| todo.id == done_earlier).unwrap();
        assert_eq!(logged.today_seconds, Some(30));
    }

    #[test]
    fn reschedule_existing_pending_appends_to_end() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let a = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        let b = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "B".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        schedule(&conn, a, "2026-07-10").unwrap();
        schedule(&conn, a, "2026-07-11").unwrap();
        schedule(&conn, b, "2026-07-10").unwrap();

        schedule(&conn, a, "2026-07-10").unwrap();

        let list = list_overlay_today(&conn, "2026-07-10").unwrap();
        assert_eq!(list[0].id, b);
        assert_eq!(list[1].id, a);
    }

    #[test]
    fn board_hides_soft_deleted_completed_todo() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        schedule(&conn, id, "2026-07-10").unwrap();
        todos::complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();
        todos::delete_or_soft(&conn, id, "2026-07-10").unwrap();

        assert!(list_for_board_date(&conn, "2026-07-10").unwrap().is_empty());
        assert_eq!(get(&conn, id, "2026-07-10").unwrap().state, "done");
    }

    #[test]
    fn create_scheduled_creates_one_current_pending_assignment() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let created = create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Việc hôm nay".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "2026-07-15",
        )
        .unwrap();

        assert_eq!(created.schedule_date.as_deref(), Some("2026-07-15"));
        assert_eq!(created.assignment_state.as_deref(), Some("pending"));
        assert_eq!(created.is_current, Some(true));
        let assignment = get(&conn, created.id, "2026-07-15").unwrap();
        assert_eq!(assignment.state, "pending");
        assert_eq!(assignment.is_current, 1);
    }

    #[test]
    fn create_scheduled_rolls_back_todo_when_schedule_date_is_invalid() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let result = create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Không được lưu".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "15-07-2026",
        );

        assert!(matches!(result, Err(DbError::Logic(_))));
        let todo_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM todos", [], |row| row.get(0))
            .unwrap();
        let assignment_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM todo_assignments", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(todo_count, 0);
        assert_eq!(assignment_count, 0);
    }

    #[test]
    fn schedule_and_unschedule_reject_done_without_changing_assignment() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Đã xong".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        schedule(&conn, id, "2026-07-18").unwrap();
        todos::complete_flow(&conn, id, "2026-07-18T10:00:00+07:00").unwrap();

        let before = get(&conn, id, "2026-07-18").unwrap();
        assert_eq!(before.state, "done");

        assert!(schedule(&conn, id, "2026-07-19").is_err());
        assert!(unschedule(&conn, id, "2026-07-18").is_err());

        let after = get(&conn, id, "2026-07-18").unwrap();
        assert_eq!(after.state, "done");
        assert_eq!(after.is_current, before.is_current);
    }

    #[test]
    fn create_scheduled_defaults_reminder_on_with_occurrence() {
        use crate::models::reminder::{
            ReminderOccurrenceState, ReminderOwnerKind, DEFAULT_REMINDER_TIME,
        };

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let created = create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Nhắc".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "2026-07-20",
        )
        .unwrap();

        assert!(created.reminder_enabled);
        assert_eq!(
            created.reminder_time.as_deref(),
            Some(DEFAULT_REMINDER_TIME)
        );
        let occ =
            reminders::find_occurrence(&conn, ReminderOwnerKind::Todo, created.id, "2026-07-20")
                .unwrap()
                .expect("occurrence");
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);
    }

    #[test]
    fn update_omission_keeps_reminder_and_unschedule_suppresses_occurrence() {
        use crate::models::reminder::{ReminderOccurrenceState, ReminderOwnerKind};
        use crate::models::todo::UpdateTodoInput;

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let created = create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Nhắc".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: Some(true),
                reminder_time: Some("14:00".into()),
                estimated_duration_minutes: None,
            },
            "2026-07-20",
        )
        .unwrap();

        update_with_schedule(
            &conn,
            created.id,
            &UpdateTodoInput {
                title: Some("Đổi tên".into()),
                notes: None,
                priority: None,
                schedule_date: None,
                reminder_enabled: None,
                reminder_time: None,
            },
            None,
            "2026-07-18",
        )
        .unwrap();

        let after_title = todos::get_by_id(&conn, created.id).unwrap();
        assert_eq!(after_title.title, "Đổi tên");
        assert!(after_title.reminder_enabled);
        assert_eq!(after_title.reminder_time.as_deref(), Some("14:00"));

        unschedule(&conn, created.id, "2026-07-18").unwrap();
        let setting = reminders::get_todo_reminder(&conn, created.id)
            .unwrap()
            .expect("setting kept");
        assert!(setting.enabled);
        assert_eq!(setting.reminder_time, "14:00");

        let occ =
            reminders::find_occurrence(&conn, ReminderOwnerKind::Todo, created.id, "2026-07-20")
                .unwrap()
                .expect("occurrence");
        assert_eq!(occ.state, ReminderOccurrenceState::Suppressed);
    }

    #[test]
    fn invalid_reminder_update_does_not_change_todo() {
        use crate::models::todo::UpdateTodoInput;

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let created = create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Giữ".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
                estimated_duration_minutes: None,
            },
            "2026-07-20",
        )
        .unwrap();

        let err = update_with_schedule(
            &conn,
            created.id,
            &UpdateTodoInput {
                title: Some("Đổi".into()),
                notes: None,
                priority: None,
                schedule_date: None,
                reminder_enabled: Some(true),
                reminder_time: Some("9:00".into()),
            },
            None,
            "2026-07-18",
        )
        .unwrap_err();
        assert!(matches!(err, DbError::Logic(_)));

        let unchanged = todos::get_by_id(&conn, created.id).unwrap();
        assert_eq!(unchanged.title, "Giữ");
        assert_eq!(unchanged.reminder_time.as_deref(), Some("09:00"));
    }
}
