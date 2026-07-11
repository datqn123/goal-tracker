use rusqlite::{params, Connection};

use crate::db::DbResult;

pub fn add_duration(
    conn: &Connection,
    todo_id: i64,
    log_date: &str,
    seconds: i64,
    created_at: &str,
) -> DbResult<()> {
    if seconds <= 0 {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO todo_time_logs (todo_id, log_date, duration_seconds, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![todo_id, log_date, seconds, created_at],
    )?;
    Ok(())
}

pub fn sum_seconds_range(conn: &Connection, from_date: &str, to_date: &str) -> DbResult<i64> {
    conn.query_row(
        "SELECT COALESCE(SUM(duration_seconds), 0) FROM todo_time_logs
         WHERE log_date >= ?1 AND log_date <= ?2",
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
}
