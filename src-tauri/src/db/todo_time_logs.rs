use rusqlite::{params, Connection, OptionalExtension};

use crate::db::DbResult;

pub fn add_duration(
    conn: &Connection,
    todo_id: i64,
    log_date: &str,
    seconds: i64,
    created_at: &str,
) -> DbResult<()> {
    add_duration_with_operation(conn, todo_id, log_date, seconds, created_at, None)
}

/// Append a time log exactly once for an optional client operation id.
///
/// The receipt and log are committed in one transaction. If the client loses
/// the response after commit and retries the same operation, the receipt turns
/// that retry into a no-op instead of duplicating the duration.
pub fn add_duration_with_operation(
    conn: &Connection,
    todo_id: i64,
    log_date: &str,
    seconds: i64,
    created_at: &str,
    operation_id: Option<&str>,
) -> DbResult<()> {
    if seconds <= 0 {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;

    if let Some(operation_id) = operation_id.filter(|value| !value.is_empty()) {
        let receipt_todo: Option<i64> = tx
            .query_row(
                "SELECT todo_id FROM todo_time_log_receipts WHERE operation_id = ?1",
                params![operation_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(receipt_todo) = receipt_todo {
            if receipt_todo != todo_id {
                return Err(crate::db::DbError::Logic(
                    "Operation ghi thời gian không thuộc Todo này".into(),
                ));
            }
            tx.commit()?;
            return Ok(());
        }
    }

    let status: String = tx.query_row(
        "SELECT status FROM todos WHERE id = ?1",
        params![todo_id],
        |row| row.get(0),
    )?;
    if !matches!(status.as_str(), "todo" | "in_progress") {
        return Err(crate::db::DbError::Logic(
            "Chỉ ghi thời gian cho Todo đang mở".into(),
        ));
    }

    if let Some(operation_id) = operation_id.filter(|value| !value.is_empty()) {
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO todo_time_log_receipts (operation_id, todo_id, created_at)
             VALUES (?1, ?2, ?3)",
            params![operation_id, todo_id, created_at],
        )?;
        if inserted == 0 {
            tx.commit()?;
            return Ok(());
        }
    }

    tx.execute(
        "INSERT INTO todo_time_logs (todo_id, log_date, duration_seconds, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![todo_id, log_date, seconds, created_at],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn sum_seconds_range(conn: &Connection, from_date: &str, to_date: &str) -> DbResult<i64> {
    conn.query_row(
        "SELECT COALESCE(SUM(l.duration_seconds), 0)
         FROM todo_time_logs l
         INNER JOIN todos t ON t.id = l.todo_id
         WHERE l.log_date >= ?1 AND l.log_date <= ?2
           AND t.status != 'cancelled'",
        params![from_date, to_date],
        |row| row.get(0),
    )
    .map_err(Into::into)
}

pub fn sum_seconds_for_todo_on_date(
    conn: &Connection,
    todo_id: i64,
    log_date: &str,
) -> DbResult<i64> {
    conn.query_row(
        "SELECT COALESCE(SUM(duration_seconds), 0) FROM todo_time_logs
         WHERE todo_id = ?1 AND log_date = ?2",
        params![todo_id, log_date],
        |row| row.get(0),
    )
    .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todos};
    use crate::models::todo::CreateTodoInput;
    use std::path::Path;

    #[test]
    fn sum_seconds_for_todo_on_date_sums_only_that_todo_and_day() {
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

        add_duration(&conn, a, "2026-07-11", 40, "2026-07-11T10:00:00+07:00").unwrap();
        add_duration(&conn, a, "2026-07-11", 20, "2026-07-11T11:00:00+07:00").unwrap();
        add_duration(&conn, a, "2026-07-10", 99, "2026-07-10T11:00:00+07:00").unwrap();
        add_duration(&conn, b, "2026-07-11", 15, "2026-07-11T11:00:00+07:00").unwrap();

        assert_eq!(
            sum_seconds_for_todo_on_date(&conn, a, "2026-07-11").unwrap(),
            60
        );
        assert_eq!(
            sum_seconds_for_todo_on_date(&conn, b, "2026-07-11").unwrap(),
            15
        );
        assert_eq!(
            sum_seconds_for_todo_on_date(&conn, a, "2026-07-12").unwrap(),
            0
        );
    }

    #[test]
    fn add_duration_rejects_completed_todo() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Khóa timer".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todos::complete_flow(&conn, id, "2026-07-18T10:00:00+07:00").unwrap();

        assert!(add_duration(&conn, id, "2026-07-18", 60, "2026-07-18T10:01:00+07:00").is_err());
        assert_eq!(
            sum_seconds_for_todo_on_date(&conn, id, "2026-07-18").unwrap(),
            0
        );
    }

    #[test]
    fn sum_seconds_range_excludes_cancelled_todo() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let kept = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Kept".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        let deleted = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Deleted".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();

        add_duration(&conn, kept, "2026-07-11", 120, "2026-07-11T10:00:00+07:00").unwrap();
        add_duration(&conn, deleted, "2026-07-11", 300, "2026-07-11T11:00:00+07:00").unwrap();

        assert_eq!(
            sum_seconds_range(&conn, "2026-07-11", "2026-07-11").unwrap(),
            420
        );

        todos::cancel_flow(&conn, deleted, "2026-07-11").unwrap();

        assert_eq!(
            sum_seconds_range(&conn, "2026-07-11", "2026-07-11").unwrap(),
            120
        );
    }

    #[test]
    fn add_duration_with_operation_is_idempotent_and_keeps_todo_open() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Không tự hoàn thành".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: Some(60),
            },
        )
        .unwrap();

        add_duration_with_operation(
            &conn,
            id,
            "2026-07-18",
            3600,
            "2026-07-18T10:00:00+07:00",
            Some("session-1-flush-1"),
        )
        .unwrap();
        add_duration_with_operation(
            &conn,
            id,
            "2026-07-18",
            3600,
            "2026-07-18T10:00:01+07:00",
            Some("session-1-flush-1"),
        )
        .unwrap();

        let status: String = conn
            .query_row("SELECT status FROM todos WHERE id = ?1", params![id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(status, "todo");
        assert_eq!(sum_seconds_for_todo_on_date(&conn, id, "2026-07-18").unwrap(), 3600);
    }
}
