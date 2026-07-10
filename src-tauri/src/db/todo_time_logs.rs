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
