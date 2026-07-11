use chrono::Utc;
use rusqlite::{params, Connection};

use crate::db::DbResult;
use crate::models::daily_log::{DailyLog, UpsertDailyLogInput};

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DailyLog> {
    Ok(DailyLog {
        id: row.get(0)?,
        goal_id: row.get(1)?,
        log_date: row.get(2)?,
        status: row.get(3)?,
        note: row.get(4)?,
        duration_minutes: row.get(5)?,
    })
}

pub fn get_for_month(
    conn: &Connection,
    goal_id: i64,
    year: i32,
    month: u32,
) -> DbResult<Vec<DailyLog>> {
    let prefix = format!("{year:04}-{month:02}");
    let mut stmt = conn.prepare(
        "SELECT id, goal_id, log_date, status, note, duration_minutes
         FROM daily_logs
         WHERE goal_id = ?1 AND log_date LIKE ?2
         ORDER BY log_date ASC",
    )?;

    let pattern = format!("{prefix}%");
    let logs = stmt
        .query_map(params![goal_id, pattern], map_row)?
        .filter_map(|row| row.ok())
        .collect();

    Ok(logs)
}

pub fn upsert(conn: &Connection, input: &UpsertDailyLogInput) -> DbResult<DailyLog> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO daily_logs
         (goal_id, log_date, status, note, duration_minutes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, COALESCE(?5, 0), ?6, ?6)
         ON CONFLICT(goal_id, log_date) DO UPDATE SET
           status = excluded.status,
           note = excluded.note,
           duration_minutes = COALESCE(?5, daily_logs.duration_minutes),
           updated_at = excluded.updated_at",
        params![
            input.goal_id,
            input.log_date,
            input.status,
            input.note,
            input.duration_minutes,
            now,
        ],
    )?;

    conn.query_row(
        "SELECT id, goal_id, log_date, status, note, duration_minutes
         FROM daily_logs WHERE goal_id = ?1 AND log_date = ?2",
        params![input.goal_id, input.log_date],
        map_row,
    )
    .map_err(Into::into)
}

pub fn delete(conn: &Connection, goal_id: i64, log_date: &str) -> DbResult<()> {
    conn.execute(
        "DELETE FROM daily_logs WHERE goal_id = ?1 AND log_date = ?2",
        params![goal_id, log_date],
    )?;
    Ok(())
}

pub type LogIndex = std::collections::HashMap<(i64, String), String>;

pub fn load_index_for_range(
    conn: &Connection,
    from_date: &str,
    to_date: &str,
) -> DbResult<LogIndex> {
    let mut stmt = conn.prepare(
        "SELECT goal_id, log_date, status FROM daily_logs
         WHERE log_date >= ?1 AND log_date <= ?2",
    )?;
    let rows = stmt.query_map(params![from_date, to_date], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;

    let mut index = LogIndex::new();
    for row in rows {
        let (goal_id, log_date, status) = row?;
        index.insert((goal_id, log_date), status);
    }
    Ok(index)
}

pub fn get_for_range(
    conn: &Connection,
    goal_id: i64,
    from_date: &str,
    to_date: &str,
) -> DbResult<Vec<DailyLog>> {
    let mut stmt = conn.prepare(
        "SELECT id, goal_id, log_date, status, note, duration_minutes
         FROM daily_logs
         WHERE goal_id = ?1 AND log_date >= ?2 AND log_date <= ?3
         ORDER BY log_date ASC",
    )?;
    let logs = stmt
        .query_map(params![goal_id, from_date, to_date], map_row)?
        .filter_map(|row| row.ok())
        .collect();
    Ok(logs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{goals, open, schema};
    use crate::models::daily_log::UpsertDailyLogInput;
    use crate::models::goal::CreateGoalInput;

    fn setup_goal(conn: &rusqlite::Connection) -> i64 {
        schema::init(conn).unwrap();
        goals::insert(
            conn,
            &CreateGoalInput {
                title: "Test".to_string(),
                description: None,
                start_date: "2026-07-01".to_string(),
                end_date: "2026-07-31".to_string(),
                category: None,
                target_minutes_total: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn upsert_and_query_month_logs() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-05".to_string(),
                status: "done".to_string(),
                note: Some("OK".to_string()),
                duration_minutes: None,
            },
        )
        .unwrap();

        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].status, "done");
        assert_eq!(logs[0].note.as_deref(), Some("OK"));
    }

    #[test]
    fn upsert_updates_existing_log() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        let input = UpsertDailyLogInput {
            goal_id,
            log_date: "2026-07-10".to_string(),
            status: "done".to_string(),
            note: None,
            duration_minutes: None,
        };
        upsert(&conn, &input).unwrap();

        upsert(
            &conn,
            &UpsertDailyLogInput {
                status: "skipped".to_string(),
                note: Some("Nghỉ".to_string()),
                ..input
            },
        )
        .unwrap();

        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert_eq!(logs[0].status, "skipped");
    }

    #[test]
    fn upsert_without_duration_preserves_existing_minutes() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-05".to_string(),
                status: "done".to_string(),
                note: None,
                duration_minutes: Some(45),
            },
        )
        .unwrap();

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-05".to_string(),
                status: "done".to_string(),
                note: Some("Updated".to_string()),
                duration_minutes: None,
            },
        )
        .unwrap();

        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert_eq!(logs[0].duration_minutes, 45);
        assert_eq!(logs[0].note.as_deref(), Some("Updated"));
    }

    #[test]
    fn delete_removes_log() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-03".to_string(),
                status: "done".to_string(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();

        delete(&conn, goal_id, "2026-07-03").unwrap();
        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert!(logs.is_empty());
    }
}
