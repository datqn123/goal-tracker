use std::collections::HashSet;

use chrono::{Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::db::{dates, reminders, DbError, DbResult};
use crate::models::reminder::{
    reminder_update_requested, resolve_create_reminder, resolve_update_reminder,
    validate_todo_reminder,
};
use crate::models::todo::{
    CreateTodoInput, Todo, TodoBoardSnapshot, UpdateTodoInput, MAX_ESTIMATED_DURATION_MINUTES,
};

fn now_rfc3339() -> String {
    Local::now().to_rfc3339()
}

fn is_active_status(status: &str) -> bool {
    matches!(status, "todo" | "in_progress")
}

pub fn validate_status(status: &str) -> DbResult<()> {
    match status {
        "todo" | "in_progress" | "done" => Ok(()),
        _ => Err(DbError::Logic("Trạng thái workflow không hợp lệ".into())),
    }
}

pub fn validate_priority(priority: &str) -> DbResult<()> {
    match priority {
        "high" | "medium" | "low" => Ok(()),
        _ => Err(DbError::Logic("Độ ưu tiên không hợp lệ".into())),
    }
}

pub fn validate_estimated_duration_minutes(duration: Option<i64>) -> DbResult<()> {
    if duration.is_some_and(|minutes| {
        minutes <= 0 || minutes > MAX_ESTIMATED_DURATION_MINUTES
    }) {
        return Err(DbError::Logic(
            "Thời lượng dự kiến phải từ 1 phút đến giới hạn an toàn".into(),
        ));
    }
    Ok(())
}

fn map_todo_row(
    id: i64,
    title: String,
    notes: Option<String>,
    status: String,
    priority: String,
    estimated_duration_minutes: Option<i64>,
    board_sort_order: i64,
    created_at: String,
    completed_at: Option<String>,
    updated_at: String,
    schedule_date: Option<String>,
    sort_order: Option<i64>,
    assignment_state: Option<String>,
    is_current: Option<i64>,
    reminder_enabled: Option<i64>,
    reminder_time: Option<String>,
) -> Todo {
    let has_row = reminder_enabled.is_some();
    Todo {
        id,
        title,
        notes,
        status,
        priority,
        estimated_duration_minutes,
        board_sort_order,
        created_at,
        completed_at,
        updated_at,
        schedule_date,
        sort_order,
        assignment_state,
        is_current: is_current.map(|v| v == 1),
        today_seconds: None,
        reminder_enabled: reminder_enabled.unwrap_or(0) == 1,
        reminder_time: if has_row { reminder_time } else { None },
    }
}

pub(crate) const TODO_SELECT_COLS: &str =
    "t.id, t.title, t.notes, t.status, t.priority, t.estimated_duration_minutes, t.board_sort_order, \
     t.created_at, t.completed_at, t.updated_at, \
     a.schedule_date, a.sort_order, a.state, a.is_current, \
     r.enabled, r.reminder_time";

pub(crate) fn map_joined_select_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Todo> {
    Ok(map_todo_row(
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
        row.get(14)?,
        row.get(15)?,
    ))
}

/// Apply create-time reminder defaults after the Todo has a schedule date.
pub(crate) fn apply_create_reminder(
    conn: &Connection,
    todo_id: i64,
    input: &CreateTodoInput,
    schedule_date: &str,
) -> DbResult<()> {
    let (enabled, time) =
        resolve_create_reminder(input.reminder_enabled, input.reminder_time.as_deref());
    validate_todo_reminder(enabled, &time, Some(schedule_date)).map_err(DbError::Logic)?;
    reminders::upsert_todo_reminder(conn, todo_id, enabled, &time)?;
    reminders::sync_todo_occurrence(conn, todo_id, enabled, &time, Some(schedule_date))?;
    Ok(())
}

/// Apply optional reminder fields on update (omission = no change).
pub(crate) fn apply_update_reminder(
    conn: &Connection,
    todo_id: i64,
    input: &UpdateTodoInput,
    schedule_date: Option<&str>,
) -> DbResult<()> {
    if !reminder_update_requested(input.reminder_enabled, &input.reminder_time) {
        if let Some(setting) = reminders::get_todo_reminder(conn, todo_id)? {
            if setting.enabled {
                if schedule_date.is_some() {
                    reminders::sync_todo_occurrence(
                        conn,
                        todo_id,
                        true,
                        &setting.reminder_time,
                        schedule_date,
                    )?;
                } else {
                    reminders::suppress_open_todo_occurrences(conn, todo_id)?;
                }
            }
        }
        return Ok(());
    }

    let existing = reminders::get_todo_reminder(conn, todo_id)?;
    let (enabled, time) = resolve_update_reminder(
        existing.as_ref().map(|s| s.enabled),
        existing.as_ref().map(|s| s.reminder_time.as_str()),
        input.reminder_enabled,
        input.reminder_time.as_deref(),
    );
    validate_todo_reminder(enabled, &time, schedule_date).map_err(DbError::Logic)?;
    reminders::upsert_todo_reminder(conn, todo_id, enabled, &time)?;
    if enabled {
        reminders::sync_todo_occurrence(conn, todo_id, true, &time, schedule_date)?;
    } else {
        reminders::suppress_open_todo_occurrences(conn, todo_id)?;
    }
    Ok(())
}

pub(crate) fn insert_in_transaction(
    tx: &Transaction<'_>,
    input: &CreateTodoInput,
) -> DbResult<i64> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(DbError::Logic("Tiêu đề todo không được trống".into()));
    }
    let priority = match &input.priority {
        Some(p) => {
            validate_priority(p)?;
            p.as_str()
        }
        None => "medium",
    };
    validate_estimated_duration_minutes(input.estimated_duration_minutes)?;
    let now = now_rfc3339();
    let max_order: i64 = tx.query_row(
        "SELECT COALESCE(MAX(board_sort_order), -1) FROM todos WHERE status = 'todo'",
        [],
        |row| row.get(0),
    )?;
    tx.execute(
        "INSERT INTO todos (title, notes, status, priority, estimated_duration_minutes, board_sort_order, created_at, completed_at, updated_at)
         VALUES (?1, ?2, 'todo', ?3, ?4, ?5, ?6, NULL, ?6)",
        params![
            title,
            input.notes,
            priority,
            input.estimated_duration_minutes,
            max_order + 1,
            now
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Kept for tests/migrations and unscheduled Todo setup; UI create uses `create_scheduled`.
#[allow(dead_code)]
pub fn insert(conn: &Connection, input: &CreateTodoInput) -> DbResult<i64> {
    let tx = conn.unchecked_transaction()?;
    let id = insert_in_transaction(&tx, input)?;
    tx.commit()?;
    Ok(id)
}

pub fn get_by_id(conn: &Connection, id: i64) -> DbResult<Todo> {
    conn.query_row(
        &format!(
            "SELECT {TODO_SELECT_COLS}
             FROM todos t
             LEFT JOIN todo_assignments a ON a.todo_id = t.id AND a.is_current = 1
             LEFT JOIN todo_reminders r ON r.todo_id = t.id
             WHERE t.id = ?1"
        ),
        params![id],
        map_joined_select_row,
    )
    .map_err(Into::into)
}

/// Unscheduled open todos; used by unit tests (UI uses kanban/overlay lists).
#[allow(dead_code)]
pub fn list_inbox(conn: &Connection) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.notes, t.status, t.priority, t.estimated_duration_minutes, t.board_sort_order,
                t.created_at, t.completed_at, t.updated_at,
                r.enabled, r.reminder_time
         FROM todos t
         LEFT JOIN todo_reminders r ON r.todo_id = t.id
         WHERE t.status IN ('todo', 'in_progress')
           AND NOT EXISTS (
             SELECT 1 FROM todo_assignments a WHERE a.todo_id = t.id AND a.is_current = 1
           )
         ORDER BY t.updated_at DESC, t.id DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(map_todo_row(
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
            row.get(7)?,
            row.get(8)?,
            row.get(9)?,
            None,
            None,
            None,
            None,
            row.get(10)?,
            row.get(11)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn list_kanban(conn: &Connection) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {TODO_SELECT_COLS}
         FROM todos t
         LEFT JOIN todo_assignments a ON a.todo_id = t.id AND a.is_current = 1
         LEFT JOIN todo_reminders r ON r.todo_id = t.id
         WHERE t.status != 'cancelled'
         ORDER BY CASE t.status
             WHEN 'todo' THEN 0
             WHEN 'in_progress' THEN 1
             WHEN 'done' THEN 2
             ELSE 3
         END ASC, t.board_sort_order ASC, t.id ASC"
    ))?;
    let rows = stmt.query_map([], map_joined_select_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn list_kanban_snapshot(conn: &Connection, today: NaiveDate) -> DbResult<TodoBoardSnapshot> {
    Ok(TodoBoardSnapshot {
        today: dates::iso(today),
        todos: list_kanban(conn)?,
    })
}

pub fn move_to_status(
    conn: &Connection,
    todo_id: i64,
    status: &str,
    ids: &[i64],
) -> DbResult<Vec<Todo>> {
    validate_status(status)?;
    if !ids.contains(&todo_id) {
        return Err(DbError::Logic("Danh sach thu tu thieu todo da keo".into()));
    }

    let tx = conn.unchecked_transaction()?;
    let now = now_rfc3339();

    let existing_status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![todo_id],
        |row| row.get(0),
    )?;
    if existing_status == "cancelled" {
        return Err(DbError::Logic("Không thể kéo todo đã hủy".into()));
    }
    if existing_status == "done" {
        return Err(DbError::Logic(
            "Todo đã Xong là trạng thái cuối và không thể di chuyển".into(),
        ));
    }

    if status == "done" {
        complete_in_transaction(&tx, todo_id, &now)?;
    } else {
        tx.execute(
            "UPDATE todos SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![status, now, todo_id],
        )?;
    }

    // `ids` is the visible spine for the target column, not the full lane order.
    for &id in ids {
        let row_status: String = tx.query_row(
            "SELECT status FROM todos WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        if row_status == "cancelled" {
            return Err(DbError::Logic("Danh sách chứa todo đã hủy".into()));
        }
        if row_status != status {
            return Err(DbError::Logic(
                "Danh sách thứ tự chứa todo không thuộc cột đích".into(),
            ));
        }
    }

    let spine: HashSet<i64> = ids.iter().copied().collect();
    let mut hidden_stmt = tx.prepare(
        "SELECT id FROM todos
         WHERE status = ?1
         ORDER BY board_sort_order ASC, id ASC",
    )?;
    let hidden: Vec<i64> = hidden_stmt
        .query_map(params![status], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|id| !spine.contains(id))
        .collect();
    drop(hidden_stmt);

    let full_order: Vec<i64> = ids.iter().copied().chain(hidden).collect();

    for (idx, &id) in full_order.iter().enumerate() {
        // Done todos are immutable except delete — do not rewrite sort/updated_at
        // when another card is completed into the done lane.
        if status == "done" && id != todo_id {
            continue;
        }
        tx.execute(
            "UPDATE todos SET board_sort_order = ?1, updated_at = ?2 WHERE id = ?3",
            params![idx as i64, now, id],
        )?;
    }

    tx.commit()?;
    list_kanban(conn)
}

pub(crate) fn update_title_notes_in_transaction(
    tx: &Transaction<'_>,
    id: i64,
    input: &UpdateTodoInput,
) -> DbResult<()> {
    let status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    match status.as_str() {
        "done" => {
            return Err(DbError::Logic("Todo đã Xong chỉ có thể bị xóa".into()));
        }
        "cancelled" => {
            return Err(DbError::Logic("Không thể sửa todo đã hủy".into()));
        }
        _ => {}
    }
    let (existing_title, existing_notes, existing_priority): (String, Option<String>, String) = tx
        .query_row(
            "SELECT title, notes, priority FROM todos WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
    let title = input
        .title
        .as_ref()
        .map(|t| t.trim().to_string())
        .unwrap_or(existing_title);
    if title.is_empty() {
        return Err(DbError::Logic("Tiêu đề todo không được trống".into()));
    }
    let notes = match &input.notes {
        Some(n) if n.trim().is_empty() => None,
        Some(n) => Some(n.trim().to_string()),
        None => existing_notes,
    };
    let priority = match &input.priority {
        Some(p) => {
            validate_priority(p)?;
            p.clone()
        }
        None => existing_priority,
    };
    let now = now_rfc3339();
    tx.execute(
        "UPDATE todos SET title = ?1, notes = ?2, priority = ?3, updated_at = ?4 WHERE id = ?5",
        params![title, notes, priority, now, id],
    )?;
    Ok(())
}

/// Convenience wrapper for tests; UI update goes through `update_with_schedule`.
#[allow(dead_code)]
pub fn update_title_notes(conn: &Connection, id: i64, input: &UpdateTodoInput) -> DbResult<Todo> {
    let tx = conn.unchecked_transaction()?;
    update_title_notes_in_transaction(&tx, id, input)?;
    tx.commit()?;
    get_by_id(conn, id)
}

pub fn extend_duration(
    conn: &Connection,
    id: i64,
    additional_minutes: i64,
) -> DbResult<Todo> {
    validate_estimated_duration_minutes(Some(additional_minutes))?;
    let tx = conn.unchecked_transaction()?;
    let (status, current): (String, Option<i64>) = tx.query_row(
        "SELECT status, estimated_duration_minutes FROM todos WHERE id = ?1",
        params![id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if !is_active_status(&status) {
        return Err(DbError::Logic(
            "Chỉ có thể tăng thời lượng cho todo đang mở".into(),
        ));
    }
    let current = current.ok_or_else(|| {
        DbError::Logic("Todo chưa có thời lượng dự kiến để tăng thêm".into())
    })?;
    let target = current.checked_add(additional_minutes).ok_or_else(|| {
        DbError::Logic("Thời lượng dự kiến vượt quá giới hạn cho phép".into())
    })?;
    validate_estimated_duration_minutes(Some(target))?;
    let now = now_rfc3339();
    tx.execute(
        "UPDATE todos SET estimated_duration_minutes = ?1, updated_at = ?2 WHERE id = ?3",
        params![target, now, id],
    )?;
    tx.commit()?;
    get_by_id(conn, id)
}

fn completion_day(now: &str) -> &str {
    now.get(..10).unwrap_or(now)
}

/// Mark current pending assignment done, or insert a done row for the completion day
/// when the todo has no current schedule (e.g. after reopen).
fn mark_current_or_ensure_done_assignment(
    tx: &Transaction<'_>,
    todo_id: i64,
    now: &str,
) -> DbResult<()> {
    let current: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, state FROM todo_assignments WHERE todo_id = ?1 AND is_current = 1",
            params![todo_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((assignment_id, state)) = current {
        if state == "pending" {
            tx.execute(
                "UPDATE todo_assignments SET state = 'done', updated_at = ?1 WHERE id = ?2",
                params![now, assignment_id],
            )?;
        }
        return Ok(());
    }

    let day = completion_day(now);
    let existing: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, state FROM todo_assignments WHERE todo_id = ?1 AND schedule_date = ?2",
            params![todo_id, day],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match existing {
        Some((assignment_id, state)) if state != "done" => {
            tx.execute(
                "UPDATE todo_assignments
                 SET state = 'done', is_current = 0, updated_at = ?1 WHERE id = ?2",
                params![now, assignment_id],
            )?;
        }
        Some((_, _)) => {}
        None => {
            tx.execute(
                "INSERT INTO todo_assignments
                 (todo_id, schedule_date, sort_order, state, is_current, created_at, updated_at)
                 VALUES (?1, ?2, 0, 'done', 0, ?3, ?3)",
                params![todo_id, day, now],
            )?;
        }
    }
    Ok(())
}

/// Shared Done side-effects for `complete_flow` and move-to-done.
fn complete_in_transaction(tx: &Transaction<'_>, todo_id: i64, now: &str) -> DbResult<()> {
    tx.execute(
        "UPDATE todos SET status = 'done', completed_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, todo_id],
    )?;
    mark_current_or_ensure_done_assignment(tx, todo_id, now)?;
    reminders::suppress_open_todo_occurrences(tx, todo_id)?;
    Ok(())
}

pub fn complete_flow(conn: &Connection, id: i64, now: &str) -> DbResult<Todo> {
    let tx = conn.unchecked_transaction()?;
    let status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    if status == "cancelled" || status == "done" {
        return Err(DbError::Logic(
            "Chỉ hoàn thành được todo đang mở (todo/in_progress)".into(),
        ));
    }

    complete_in_transaction(&tx, id, now)?;

    tx.commit()?;
    get_by_id(conn, id)
}

pub fn reopen_flow(conn: &Connection, id: i64) -> DbResult<Todo> {
    let todo = get_by_id(conn, id)?;
    Err(DbError::Logic(if todo.status == "done" {
        "Todo đã Xong là trạng thái cuối và không thể mở lại".into()
    } else {
        "Todo này không ở trạng thái Xong".into()
    }))
}

/// `today_iso` = local today used to decide cancel assignment rule (> today only).
pub fn cancel_flow(conn: &Connection, id: i64, today_iso: &str) -> DbResult<Todo> {
    let tx = conn.unchecked_transaction()?;
    let status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    if !is_active_status(&status) {
        return Err(DbError::Logic("Chỉ hủy được todo đang mở".into()));
    }
    let now = now_rfc3339();
    let current: Option<(i64, String, String)> = tx
        .query_row(
            "SELECT id, schedule_date, state FROM todo_assignments
             WHERE todo_id = ?1 AND is_current = 1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;

    if let Some((assignment_id, schedule_date, _state)) = current {
        if schedule_date.as_str() > today_iso {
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
    }

    tx.execute(
        "UPDATE todos SET status = 'cancelled', updated_at = ?1 WHERE id = ?2",
        params![now, id],
    )?;
    reminders::suppress_open_todo_occurrences(&tx, id)?;
    tx.commit()?;
    get_by_id(conn, id)
}

pub fn delete_or_soft(conn: &Connection, id: i64, today_iso: &str) -> DbResult<()> {
    let todo = get_by_id(conn, id)?;
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM todo_assignments WHERE todo_id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    if count == 0 {
        conn.execute("DELETE FROM todos WHERE id = ?1", params![id])?;
        Ok(())
    } else if is_active_status(&todo.status) {
        cancel_flow(conn, id, today_iso)?;
        Ok(())
    } else if todo.status == "done" {
        let tx = conn.unchecked_transaction()?;
        let now = now_rfc3339();
        tx.execute(
            "UPDATE todos SET status = 'cancelled', updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        tx.execute(
            "UPDATE todo_assignments SET is_current = 0, updated_at = ?1
             WHERE todo_id = ?2 AND is_current = 1",
            params![now, id],
        )?;
        reminders::suppress_open_todo_occurrences(&tx, id)?;
        tx.commit()?;
        Ok(())
    } else {
        // Soft-deleted/cancelled is already hidden; keep historical rows intact.
        Ok(())
    }
}

    #[cfg(test)]
    mod tests {
    use super::*;
    use crate::db::{open, reminder_schedule, reminders, schema, todo_assignments};
    use crate::models::reminder::{ReminderOccurrenceState, ReminderOwnerKind};
    use chrono::{Local, NaiveTime};
    use std::path::Path;

    #[test]
    fn complete_updates_todo_and_assignment_together() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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
        todo_assignments::schedule(&conn, id, "2026-07-10").unwrap();
        complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();
        let t = get_by_id(&conn, id).unwrap();
        assert_eq!(t.status, "done");
        let a = todo_assignments::get(&conn, id, "2026-07-10").unwrap();
        assert_eq!(a.state, "done");
    }

    #[test]
    fn complete_and_move_to_done_share_side_effects() {
        fn setup(conn: &Connection, title: &str) -> (i64, i64) {
            let id = insert(
                conn,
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
            .unwrap();
            todo_assignments::schedule(conn, id, "2026-07-10").unwrap();
            reminders::upsert_todo_reminder(conn, id, true, "09:00").unwrap();
            let day = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
            let due =
                reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
            let occ = reminder_schedule::upsert_scheduled_occurrence(
                conn,
                ReminderOwnerKind::Todo,
                id,
                day,
                due,
            )
            .unwrap();
            (id, occ.id)
        }

        fn observe(
            conn: &Connection,
            id: i64,
            occ_id: i64,
        ) -> (String, bool, String, ReminderOccurrenceState) {
            let t = get_by_id(conn, id).unwrap();
            let a = todo_assignments::get(conn, id, "2026-07-10").unwrap();
            let occ = reminders::get_occurrence(conn, occ_id).unwrap();
            (
                t.status.clone(),
                t.completed_at.is_some(),
                a.state.clone(),
                occ.state,
            )
        }

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let (id_complete, occ_complete) = setup(&conn, "via complete");
        let (id_move, occ_move) = setup(&conn, "via move");

        complete_flow(&conn, id_complete, "2026-07-10T12:00:00+07:00").unwrap();
        move_to_status(&conn, id_move, "done", &[id_move]).unwrap();

        let via_complete = observe(&conn, id_complete, occ_complete);
        let via_move = observe(&conn, id_move, occ_move);
        assert_eq!(via_complete, via_move);
        assert_eq!(via_complete.0, "done");
        assert!(via_complete.1);
        assert_eq!(via_complete.2, "done");
        assert_eq!(via_complete.3, ReminderOccurrenceState::Suppressed);
    }

    #[test]
    fn cancel_future_cancels_assignment_but_today_keeps_pending() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = "2026-07-10";
        let future = "2026-07-12";
        let id_today = insert(
            &conn,
            &CreateTodoInput {
                title: "T".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, id_today, today).unwrap();
        cancel_flow(&conn, id_today, today).unwrap();
        assert_eq!(
            todo_assignments::get(&conn, id_today, today).unwrap().state,
            "pending"
        );
        assert_eq!(get_by_id(&conn, id_today).unwrap().status, "cancelled");

        let id_fut = insert(
            &conn,
            &CreateTodoInput {
                title: "F".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, id_fut, future).unwrap();
        cancel_flow(&conn, id_fut, today).unwrap();
        assert_eq!(
            todo_assignments::get(&conn, id_fut, future).unwrap().state,
            "cancelled"
        );
    }

    #[test]
    fn hard_delete_only_without_assignments() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateTodoInput {
                title: "X".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        delete_or_soft(&conn, id, "2026-07-10").unwrap();
        assert!(get_by_id(&conn, id).is_err());

        let id2 = insert(
            &conn,
            &CreateTodoInput {
                title: "Y".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, id2, "2026-07-10").unwrap();
        delete_or_soft(&conn, id2, "2026-07-10").unwrap();
        assert_eq!(get_by_id(&conn, id2).unwrap().status, "cancelled");
        assert!(todo_assignments::get(&conn, id2, "2026-07-10").is_ok());
    }

    #[test]
    fn update_can_clear_notes_with_empty_string() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: Some("Chi tiết".into()),
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();

        let updated = update_title_notes(
            &conn,
            id,
            &UpdateTodoInput {
                title: None,
                notes: Some(String::new()),
                priority: None,
                schedule_date: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap();

        assert!(updated.notes.is_none());
    }

    #[test]
    fn insert_defaults_move_and_unscheduled_complete() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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
        let inserted = get_by_id(&conn, id).unwrap();
        assert_eq!(inserted.status, "todo");
        assert_eq!(inserted.priority, "medium");

        move_to_status(&conn, id, "in_progress", &[id]).unwrap();
        assert_eq!(get_by_id(&conn, id).unwrap().status, "in_progress");

        complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();
        assert_eq!(get_by_id(&conn, id).unwrap().status, "done");
    }

    #[test]
    fn move_to_done_sets_completed_at_and_assignment() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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
        todo_assignments::schedule(&conn, id, "2026-07-10").unwrap();
        move_to_status(&conn, id, "done", &[id]).unwrap();
        let done = get_by_id(&conn, id).unwrap();
        assert_eq!(done.status, "done");
        assert!(done.completed_at.is_some());
        assert_eq!(
            todo_assignments::get(&conn, id, "2026-07-10")
                .unwrap()
                .state,
            "done"
        );
    }

    #[test]
    fn invalid_priority_or_status_returns_logic_error() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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

        let priority_err = update_title_notes(
            &conn,
            id,
            &UpdateTodoInput {
                title: None,
                notes: None,
                priority: Some("urgent".into()),
                schedule_date: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap_err();
        assert!(matches!(priority_err, DbError::Logic(_)));

        for invalid_status in ["cancelled", "backlog"] {
            let status_err = move_to_status(&conn, id, invalid_status, &[id]).unwrap_err();
            assert!(matches!(status_err, DbError::Logic(_)));
            assert_eq!(get_by_id(&conn, id).unwrap().status, "todo");
        }
    }

    #[test]
    fn complete_marks_scheduled_pending_assignment_done() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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
        todo_assignments::schedule(&conn, id, "2026-07-10").unwrap();
        complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();
        assert_eq!(get_by_id(&conn, id).unwrap().status, "done");
        assert_eq!(
            todo_assignments::get(&conn, id, "2026-07-10")
                .unwrap()
                .state,
            "done"
        );
    }

    #[test]
    fn cancel_rejects_completed_todo_without_changing_assignment() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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
        todo_assignments::schedule(&conn, id, "2026-07-10").unwrap();
        complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();

        let result = cancel_flow(&conn, id, "2026-07-10");

        assert!(result.is_err());
        assert_eq!(get_by_id(&conn, id).unwrap().status, "done");
        assert_eq!(
            todo_assignments::get(&conn, id, "2026-07-10")
                .unwrap()
                .state,
            "done"
        );
    }

    #[test]
    fn delete_completed_todo_soft_hides_and_preserves_done_history() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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
        todo_assignments::schedule(&conn, id, "2026-07-10").unwrap();
        complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();

        delete_or_soft(&conn, id, "2026-07-10").unwrap();

        assert_eq!(get_by_id(&conn, id).unwrap().status, "cancelled");
        let assignment = todo_assignments::get(&conn, id, "2026-07-10").unwrap();
        assert_eq!(assignment.state, "done");
        assert_eq!(assignment.is_current, 0);
    }

    #[test]
    fn list_kanban_snapshot_uses_supplied_backend_date() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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

        let snapshot =
            list_kanban_snapshot(&conn, chrono::NaiveDate::from_ymd_opt(2026, 7, 15).unwrap())
                .unwrap();

        assert_eq!(snapshot.today, "2026-07-15");
        assert_eq!(
            snapshot
                .todos
                .iter()
                .map(|todo| todo.id)
                .collect::<Vec<_>>(),
            vec![id]
        );
    }

    #[test]
    fn insert_uses_provided_priority_and_defaults_to_medium() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let high_id = insert(
            &conn,
            &CreateTodoInput {
                title: "High".into(),
                notes: None,
                priority: Some("high".into()),
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        assert_eq!(get_by_id(&conn, high_id).unwrap().priority, "high");

        let default_id = insert(
            &conn,
            &CreateTodoInput {
                title: "Default".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        assert_eq!(get_by_id(&conn, default_id).unwrap().priority, "medium");
    }

    #[test]
    fn insert_rejects_invalid_priority() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let err = insert(
            &conn,
            &CreateTodoInput {
                title: "Bad".into(),
                notes: None,
                priority: Some("urgent".into()),
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap_err();
        assert!(matches!(err, DbError::Logic(_)));
    }

    #[test]
    fn completed_todo_rejects_move_reorder_reopen_and_update() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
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
        complete_flow(&conn, id, "2026-07-18T10:15:00+07:00").unwrap();
        let completed_at = get_by_id(&conn, id).unwrap().completed_at;

        for destination in ["todo", "in_progress", "done"] {
            assert!(move_to_status(&conn, id, destination, &[id]).is_err());
        }
        assert!(reopen_flow(&conn, id).is_err());
        assert!(update_title_notes(
            &conn,
            id,
            &UpdateTodoInput {
                title: Some("Đổi tên".into()),
                notes: Some("Đổi ghi chú".into()),
                priority: Some("high".into()),
                schedule_date: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .is_err());

        let unchanged = get_by_id(&conn, id).unwrap();
        assert_eq!(unchanged.status, "done");
        assert_eq!(unchanged.title, "Đã xong");
        assert_eq!(unchanged.completed_at, completed_at);
    }

    #[test]
    fn completing_done_twice_does_not_rewrite_completed_at() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateTodoInput {
                title: "Một lần".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        complete_flow(&conn, id, "2026-07-18T10:00:00+07:00").unwrap();
        assert!(complete_flow(&conn, id, "2026-07-19T10:00:00+07:00").is_err());
        assert_eq!(
            get_by_id(&conn, id).unwrap().completed_at.as_deref(),
            Some("2026-07-18T10:00:00+07:00")
        );
    }

    #[test]
    fn move_into_done_lane_does_not_mutate_existing_done_todos() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let done_id = insert(
            &conn,
            &CreateTodoInput {
                title: "Đã xong trước".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        complete_flow(&conn, done_id, "2026-07-18T09:00:00+07:00").unwrap();
        let before = get_by_id(&conn, done_id).unwrap();

        let open_id = insert(
            &conn,
            &CreateTodoInput {
                title: "Vừa xong".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        // FE sends existing done IDs plus the dragged card when completing via drop.
        move_to_status(&conn, open_id, "done", &[open_id, done_id]).unwrap();

        let after = get_by_id(&conn, done_id).unwrap();
        assert_eq!(after.board_sort_order, before.board_sort_order);
        assert_eq!(after.updated_at, before.updated_at);
        assert_eq!(after.completed_at, before.completed_at);
        assert_eq!(get_by_id(&conn, open_id).unwrap().status, "done");
    }

    #[test]
    fn move_to_status_merges_visible_spine_then_hidden_by_old_sort() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let mk = |title: &str| {
            insert(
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
        // Column order A,B,C,D (sort 0..3). Caller only "sees" D,B → spine [D,B].
        let a = mk("A");
        let b = mk("B");
        let c = mk("C");
        let d = mk("D");

        move_to_status(&conn, d, "todo", &[d, b]).unwrap();

        let lane: Vec<(i64, i64)> = list_kanban(&conn)
            .unwrap()
            .into_iter()
            .filter(|t| t.status == "todo")
            .map(|t| (t.id, t.board_sort_order))
            .collect();
        assert_eq!(
            lane,
            vec![(d, 0), (b, 1), (a, 2), (c, 3)],
            "fullOrder = spine [D,B] ++ hidden [A,C] by old sort"
        );
    }

    #[test]
    fn legacy_todo_without_reminder_row_maps_disabled() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let now = "2026-07-18T10:00:00+07:00";
        conn.execute(
            "INSERT INTO todos (title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
             VALUES ('Legacy', NULL, 'todo', 'medium', 0, ?1, NULL, ?1)",
            params![now],
        )
        .unwrap();
        let t = get_by_id(&conn, 1).unwrap();
        assert!(!t.reminder_enabled);
        assert!(t.reminder_time.is_none());
    }

    #[test]
    fn list_kanban_includes_reminder_fields_from_join() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let created = todo_assignments::create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "R".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "2026-07-18",
        )
        .unwrap();
        assert!(created.reminder_enabled);
        assert_eq!(
            created.reminder_time.as_deref(),
            Some(crate::models::reminder::DEFAULT_REMINDER_TIME)
        );
        let board = list_kanban(&conn).unwrap();
        let found = board.iter().find(|t| t.id == created.id).unwrap();
        assert!(found.reminder_enabled);
        assert_eq!(
            found.reminder_time.as_deref(),
            Some(crate::models::reminder::DEFAULT_REMINDER_TIME)
        );
    }

    #[test]
    fn complete_suppresses_occurrence_without_changing_reminder_setting() {
        use crate::db::reminder_schedule;
        use crate::db::todo_assignments;
        use crate::models::reminder::{ReminderOccurrenceState, ReminderOwnerKind};
        use chrono::{NaiveDate, NaiveTime};

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let created = todo_assignments::create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Done before fire".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: Some(true),
                reminder_time: Some("18:00".into()),
                estimated_duration_minutes: None,
            },
            "2026-07-20",
        )
        .unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 20).unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(18, 0, 0).unwrap());
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            created.id,
            day,
            due,
        )
        .unwrap();

        complete_flow(&conn, created.id, "2026-07-18T10:00:00+07:00").unwrap();

        let after = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(after.state, ReminderOccurrenceState::Suppressed);
        let setting = reminders::get_todo_reminder(&conn, created.id)
            .unwrap()
            .expect("setting kept");
        assert!(setting.enabled);
        assert_eq!(setting.reminder_time, "18:00");
        let todo = get_by_id(&conn, created.id).unwrap();
        assert!(todo.reminder_enabled);
        assert_eq!(todo.reminder_time.as_deref(), Some("18:00"));
    }

    #[test]
    fn hard_delete_todo_cascades_reminder_rows() {
        use crate::db::reminder_schedule;
        use crate::models::reminder::ReminderOwnerKind;
        use chrono::{NaiveDate, NaiveTime};

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateTodoInput {
                title: "No assignment".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: Some(false),
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        reminders::upsert_todo_reminder(&conn, id, true, "09:00").unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 20).unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            id,
            day,
            due,
        )
        .unwrap();

        delete_or_soft(&conn, id, "2026-07-18").unwrap();

        assert!(reminders::get_todo_reminder(&conn, id).unwrap().is_none());
        let occ_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM reminder_occurrences WHERE todo_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(occ_count, 0);
    }

    #[test]
    fn sync_after_suppress_does_not_revive_past_due() {
        use crate::db::reminder_schedule;
        use crate::db::todo_assignments;
        use crate::models::reminder::{ReminderOccurrenceState, ReminderOwnerKind};
        use chrono::{NaiveDate, NaiveTime, TimeZone};

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let created = todo_assignments::create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Past".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
                estimated_duration_minutes: None,
            },
            "2026-07-18",
        )
        .unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            created.id,
            day,
            due,
        )
        .unwrap();
        reminders::suppress_open_todo_occurrences(&conn, created.id).unwrap();

        let afternoon = Local
            .with_ymd_and_hms(2026, 7, 18, 15, 0, 0)
            .single()
            .unwrap();
        reminders::sync_todo_occurrence_at(
            &conn,
            created.id,
            true,
            "09:00",
            Some("2026-07-18"),
            afternoon,
        )
        .unwrap();
        assert_eq!(
            reminders::get_occurrence(&conn, occ.id).unwrap().state,
            ReminderOccurrenceState::Suppressed
        );
    }

    #[test]
    fn estimated_duration_round_trips_and_rejects_non_positive_values() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateTodoInput {
                title: "Duration".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: Some(120),
            },
        )
        .unwrap();
        assert_eq!(get_by_id(&conn, id).unwrap().estimated_duration_minutes, Some(120));
        assert_eq!(list_inbox(&conn).unwrap()[0].estimated_duration_minutes, Some(120));

        for invalid in [0, -1, MAX_ESTIMATED_DURATION_MINUTES + 1, i64::MAX] {
            let err = insert(
                &conn,
                &CreateTodoInput {
                    title: "Invalid duration".into(),
                    notes: None,
                    priority: None,
                    status: None,
                    reminder_enabled: None,
                    reminder_time: None,
                    estimated_duration_minutes: Some(invalid),
                },
            )
            .unwrap_err();
            assert!(err.to_string().contains("Thời lượng dự kiến"));
        }

        let updated = update_title_notes(
            &conn,
            id,
            &UpdateTodoInput {
                title: Some("Duration unchanged".into()),
                notes: None,
                priority: None,
                schedule_date: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap();
        assert_eq!(updated.estimated_duration_minutes, Some(120));
    }

    #[test]
    fn extend_duration_is_atomic_and_rejects_closed_or_overflowed_todos() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateTodoInput {
                title: "Extend".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: Some(60),
            },
        )
        .unwrap();
        assert_eq!(extend_duration(&conn, id, 30).unwrap().estimated_duration_minutes, Some(90));
        assert!(extend_duration(&conn, id, 0).is_err());
        assert!(extend_duration(&conn, id, -1).is_err());

        conn.execute(
            "UPDATE todos SET estimated_duration_minutes = ?1 WHERE id = ?2",
            params![i64::MAX, id],
        )
        .unwrap();
        assert!(extend_duration(&conn, id, 1).is_err());

        conn.execute("UPDATE todos SET status = 'done' WHERE id = ?1", params![id])
            .unwrap();
        assert!(extend_duration(&conn, id, 1).is_err());

        conn.execute("UPDATE todos SET status = 'cancelled' WHERE id = ?1", params![id])
            .unwrap();
        assert!(extend_duration(&conn, id, 1).is_err());

        let no_duration_id = insert(
            &conn,
            &CreateTodoInput {
                title: "No duration".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        assert!(extend_duration(&conn, no_duration_id, 1).is_err());
    }
}
