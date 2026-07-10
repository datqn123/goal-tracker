use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};

use crate::db::{DbError, DbResult};
use crate::models::todo::{CreateTodoInput, Todo, UpdateTodoInput};

fn now_rfc3339() -> String {
    Local::now().to_rfc3339()
}

fn is_active_status(status: &str) -> bool {
    matches!(status, "backlog" | "todo" | "in_progress")
}

pub fn validate_status(status: &str) -> DbResult<()> {
    match status {
        "backlog" | "todo" | "in_progress" | "done" => Ok(()),
        _ => Err(DbError::Logic("Trạng thái workflow không hợp lệ".into())),
    }
}

pub fn validate_priority(priority: &str) -> DbResult<()> {
    match priority {
        "high" | "medium" | "low" => Ok(()),
        _ => Err(DbError::Logic("Độ ưu tiên không hợp lệ".into())),
    }
}

fn map_todo_row(
    id: i64,
    title: String,
    notes: Option<String>,
    status: String,
    priority: String,
    board_sort_order: i64,
    created_at: String,
    completed_at: Option<String>,
    updated_at: String,
    schedule_date: Option<String>,
    sort_order: Option<i64>,
    assignment_state: Option<String>,
    is_current: Option<i64>,
) -> Todo {
    Todo {
        id,
        title,
        notes,
        status,
        priority,
        board_sort_order,
        created_at,
        completed_at,
        updated_at,
        schedule_date,
        sort_order,
        assignment_state,
        is_current: is_current.map(|v| v == 1),
    }
}

const TODO_SELECT_COLS: &str = "t.id, t.title, t.notes, t.status, t.priority, t.board_sort_order, \
     t.created_at, t.completed_at, t.updated_at, \
     a.schedule_date, a.sort_order, a.state, a.is_current";

fn map_joined_select_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Todo> {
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
    ))
}

pub fn insert(conn: &Connection, input: &CreateTodoInput) -> DbResult<i64> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(DbError::Logic("Tiêu đề todo không được trống".into()));
    }
    let now = now_rfc3339();
    let max_order: i64 = conn.query_row(
        "SELECT COALESCE(MAX(board_sort_order), -1) FROM todos WHERE status = 'backlog'",
        [],
        |row| row.get(0),
    )?;
    let board_sort_order = max_order + 1;
    conn.execute(
        "INSERT INTO todos (title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
         VALUES (?1, ?2, 'backlog', 'medium', ?3, ?4, NULL, ?4)",
        params![title, input.notes, board_sort_order, now],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn get_by_id(conn: &Connection, id: i64) -> DbResult<Todo> {
    conn.query_row(
        &format!(
            "SELECT {TODO_SELECT_COLS}
             FROM todos t
             LEFT JOIN todo_assignments a ON a.todo_id = t.id AND a.is_current = 1
             WHERE t.id = ?1"
        ),
        params![id],
        map_joined_select_row,
    )
    .map_err(Into::into)
}

pub fn list_inbox(conn: &Connection) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.notes, t.status, t.priority, t.board_sort_order,
                t.created_at, t.completed_at, t.updated_at
         FROM todos t
         WHERE t.status IN ('backlog', 'todo', 'in_progress')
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
            None,
            None,
            None,
            None,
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
         WHERE t.status != 'cancelled'
         ORDER BY CASE t.status
             WHEN 'backlog' THEN 0
             WHEN 'todo' THEN 1
             WHEN 'in_progress' THEN 2
             WHEN 'done' THEN 3
             ELSE 4
         END ASC, t.board_sort_order ASC, t.id ASC"
    ))?;
    let rows = stmt.query_map([], map_joined_select_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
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

    if status == "done" {
        tx.execute(
            "UPDATE todos SET status = 'done', completed_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, todo_id],
        )?;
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
        }
    } else if existing_status == "done" {
        tx.execute(
            "UPDATE todos SET status = ?1, completed_at = NULL, updated_at = ?2 WHERE id = ?3",
            params![status, now, todo_id],
        )?;
        tx.execute(
            "UPDATE todo_assignments SET is_current = 0, updated_at = ?1
             WHERE todo_id = ?2 AND is_current = 1",
            params![now, todo_id],
        )?;
    } else {
        tx.execute(
            "UPDATE todos SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![status, now, todo_id],
        )?;
    }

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

    for (idx, &id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE todos SET board_sort_order = ?1, updated_at = ?2 WHERE id = ?3",
            params![idx as i64, now, id],
        )?;
    }

    tx.commit()?;
    list_kanban(conn)
}

pub fn update_title_notes(conn: &Connection, id: i64, input: &UpdateTodoInput) -> DbResult<Todo> {
    let existing = get_by_id(conn, id)?;
    if existing.status == "cancelled" {
        return Err(DbError::Logic("Không thể sửa todo đã hủy".into()));
    }
    let title = input
        .title
        .as_ref()
        .map(|t| t.trim().to_string())
        .unwrap_or(existing.title);
    if title.is_empty() {
        return Err(DbError::Logic("Tiêu đề todo không được trống".into()));
    }
    let notes = match &input.notes {
        Some(n) if n.trim().is_empty() => None,
        Some(n) => Some(n.trim().to_string()),
        None => existing.notes,
    };
    let priority = match &input.priority {
        Some(p) => {
            validate_priority(p)?;
            p.clone()
        }
        None => existing.priority,
    };
    let now = now_rfc3339();
    conn.execute(
        "UPDATE todos SET title = ?1, notes = ?2, priority = ?3, updated_at = ?4 WHERE id = ?5",
        params![title, notes, priority, now, id],
    )?;
    get_by_id(conn, id)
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
            "Chỉ hoàn thành được todo đang mở (backlog/todo/in_progress)".into(),
        ));
    }
    let current: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, state FROM todo_assignments WHERE todo_id = ?1 AND is_current = 1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;

    tx.execute(
        "UPDATE todos SET status = 'done', completed_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, id],
    )?;

    if let Some((assignment_id, state)) = current {
        if state == "pending" {
            tx.execute(
                "UPDATE todo_assignments SET state = 'done', updated_at = ?1 WHERE id = ?2",
                params![now, assignment_id],
            )?;
        }
    }

    tx.commit()?;
    get_by_id(conn, id)
}

pub fn reopen_flow(conn: &Connection, id: i64) -> DbResult<Todo> {
    let tx = conn.unchecked_transaction()?;
    let status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    if status != "done" {
        return Err(DbError::Logic("Chỉ mở lại được todo đã hoàn thành".into()));
    }
    let now = now_rfc3339();
    let max_order: i64 = tx.query_row(
        "SELECT COALESCE(MAX(board_sort_order), -1) FROM todos WHERE status = 'backlog'",
        [],
        |row| row.get(0),
    )?;
    tx.execute(
        "UPDATE todos SET status = 'backlog', completed_at = NULL, board_sort_order = ?1, updated_at = ?2 WHERE id = ?3",
        params![max_order + 1, now, id],
    )?;
    tx.execute(
        "UPDATE todo_assignments SET is_current = 0, updated_at = ?1
         WHERE todo_id = ?2 AND is_current = 1",
        params![now, id],
    )?;
    tx.commit()?;
    get_by_id(conn, id)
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
        tx.commit()?;
        Ok(())
    } else {
        // Soft-deleted/cancelled is already hidden; keep historical rows intact.
        Ok(())
    }
}

pub fn assignment_count(conn: &Connection, todo_id: i64) -> DbResult<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM todo_assignments WHERE todo_id = ?1",
        params![todo_id],
        |row| row.get(0),
    )
    .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todo_assignments};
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
            },
        )
        .unwrap();
        let inserted = get_by_id(&conn, id).unwrap();
        assert_eq!(inserted.status, "backlog");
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

        move_to_status(&conn, id, "todo", &[id]).unwrap();
        let reopened = get_by_id(&conn, id).unwrap();
        assert_eq!(reopened.status, "todo");
        assert!(reopened.completed_at.is_none());
        // Dragging out of done clears current assignment like reopen_flow.
        let still_current: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM todo_assignments WHERE todo_id = ?1 AND is_current = 1",
                rusqlite::params![id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(still_current, 0);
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
            },
        )
        .unwrap_err();
        assert!(matches!(priority_err, DbError::Logic(_)));

        let status_err = move_to_status(&conn, id, "cancelled", &[id]).unwrap_err();
        assert!(matches!(status_err, DbError::Logic(_)));
        assert_eq!(get_by_id(&conn, id).unwrap().status, "backlog");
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
    fn reopen_keeps_done_history_and_returns_to_inbox() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, id, "2026-07-10").unwrap();
        complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();

        let reopened = reopen_flow(&conn, id).unwrap();

        assert_eq!(reopened.status, "backlog");
        assert_eq!(reopened.is_current, None);
        assert_eq!(
            todo_assignments::get(&conn, id, "2026-07-10")
                .unwrap()
                .state,
            "done"
        );
        assert!(list_inbox(&conn).unwrap().iter().any(|todo| todo.id == id));
    }
}
