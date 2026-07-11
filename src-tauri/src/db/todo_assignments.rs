use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};

use crate::db::{dates, todo_time_logs, todos, DbError, DbResult};
use crate::models::todo::Todo;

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
    Ok(Todo {
        id: row.get(0)?,
        title: row.get(1)?,
        notes: row.get(2)?,
        status: row.get(3)?,
        priority: row.get(4)?,
        board_sort_order: row.get(5)?,
        created_at: row.get(6)?,
        completed_at: row.get(7)?,
        updated_at: row.get(8)?,
        schedule_date: row.get(9)?,
        sort_order: row.get(10)?,
        assignment_state: row.get(11)?,
        is_current: row.get::<_, Option<i64>>(12)?.map(|v| v == 1),
        today_seconds: None,
    })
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

pub fn schedule(conn: &Connection, todo_id: i64, date: &str) -> DbResult<Todo> {
    validate_date(date)?;
    let todo = todos::get_by_id(conn, todo_id)?;
    if todo.status == "done" || todo.status == "cancelled" {
        return Err(DbError::Logic(
            "Chỉ schedule được todo đang mở (reopen trước nếu đã done)".into(),
        ));
    }

    let tx = conn.unchecked_transaction()?;
    let now = now_rfc3339();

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

    tx.execute(
        "UPDATE todo_assignments SET is_current = 0, updated_at = ?1
         WHERE todo_id = ?2 AND is_current = 1",
        params![now, todo_id],
    )?;

    let max_order: i64 = tx.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) FROM todo_assignments WHERE schedule_date = ?1",
        params![date],
        |row| row.get(0),
    )?;
    let next_order = max_order + 1;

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
                 SET is_current = 1, sort_order = ?1, updated_at = ?2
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

    tx.commit()?;
    todos::get_by_id(conn, todo_id)
}

pub fn unschedule(conn: &Connection, todo_id: i64) -> DbResult<()> {
    let now = now_rfc3339();
    let changed = conn.execute(
        "UPDATE todo_assignments SET is_current = 0, updated_at = ?1
         WHERE todo_id = ?2 AND is_current = 1",
        params![now, todo_id],
    )?;
    if changed == 0 {
        return Err(DbError::Logic("Todo không đang gắn ngày hiện tại".into()));
    }
    Ok(())
}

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

pub fn list_overlay_today(conn: &Connection, date: &str) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.notes, t.status, t.priority, t.board_sort_order,
                t.created_at, t.completed_at, t.updated_at,
                a.schedule_date, a.sort_order, a.state, a.is_current
         FROM todo_assignments a
         JOIN todos t ON t.id = a.todo_id
         WHERE a.schedule_date = ?1
           AND a.is_current = 1
           AND a.state = 'pending'
           AND t.status != 'cancelled'
         ORDER BY a.sort_order ASC, t.id ASC",
    )?;
    let rows = stmt.query_map(params![date], map_joined_todo)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn list_overlay_todos(conn: &Connection) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.notes, t.status, t.priority, t.board_sort_order,
                t.created_at, t.completed_at, t.updated_at,
                a.schedule_date, a.sort_order, a.state, a.is_current
         FROM todos t
         LEFT JOIN todo_assignments a ON a.todo_id = t.id AND a.is_current = 1
         WHERE t.status IN ('todo', 'in_progress')
         ORDER BY CASE t.status
             WHEN 'todo' THEN 0
             WHEN 'in_progress' THEN 1
         END ASC, t.board_sort_order ASC, t.id ASC",
    )?;
    let rows = stmt.query_map([], map_joined_todo)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    let today = dates::iso(dates::local_today());
    for todo in &mut out {
        todo.today_seconds = Some(todo_time_logs::sum_seconds_for_todo_on_date(
            conn, todo.id, &today,
        )?);
    }
    Ok(out)
}

pub fn list_for_board_date(conn: &Connection, date: &str) -> DbResult<Vec<Todo>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.notes, t.status, t.priority, t.board_sort_order,
                t.created_at, t.completed_at, t.updated_at,
                a.schedule_date, a.sort_order, a.state, a.is_current
         FROM todo_assignments a
         JOIN todos t ON t.id = a.todo_id
         WHERE a.schedule_date = ?1
           AND (a.is_current = 1 OR a.state = 'done')
           AND a.state != 'cancelled'
           AND t.status != 'cancelled'
         ORDER BY a.sort_order ASC, t.id ASC",
    )?;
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
    fn move_keeps_previous_day_pending_obligation() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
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
            },
        )
        .unwrap();
        let b = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "B".into(),
                notes: None,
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
            },
        )
        .unwrap();
        let in_progress = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "In progress".into(),
                notes: None,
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
    fn reschedule_existing_pending_appends_to_end() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let a = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
            },
        )
        .unwrap();
        let b = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "B".into(),
                notes: None,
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
            },
        )
        .unwrap();
        schedule(&conn, id, "2026-07-10").unwrap();
        todos::complete_flow(&conn, id, "2026-07-10T12:00:00+07:00").unwrap();
        todos::delete_or_soft(&conn, id, "2026-07-10").unwrap();

        assert!(list_for_board_date(&conn, "2026-07-10").unwrap().is_empty());
        assert_eq!(get(&conn, id, "2026-07-10").unwrap().state, "done");
    }
}
