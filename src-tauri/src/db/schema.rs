use rusqlite::Connection;

use crate::db::DbResult;

fn has_column(conn: &Connection, table: &str, column: &str) -> DbResult<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn init(conn: &Connection) -> DbResult<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS goals (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            description TEXT,
            start_date TEXT NOT NULL,
            end_date TEXT NOT NULL,
            created_at TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT 'general',
            target_minutes_total INTEGER
        );

        CREATE TABLE IF NOT EXISTS daily_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            goal_id INTEGER NOT NULL,
            log_date TEXT NOT NULL,
            status TEXT NOT NULL CHECK(status IN ('done', 'skipped')),
            note TEXT,
            duration_minutes INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (goal_id) REFERENCES goals(id) ON DELETE CASCADE,
            UNIQUE(goal_id, log_date)
        );

        CREATE INDEX IF NOT EXISTS idx_daily_logs_goal_id ON daily_logs(goal_id);
        CREATE INDEX IF NOT EXISTS idx_daily_logs_goal_date ON daily_logs(goal_id, log_date);
        ",
    )?;

    if !has_column(conn, "goals", "category")? {
        conn.execute("ALTER TABLE goals ADD COLUMN category TEXT NOT NULL DEFAULT 'general'", [])?;
    }
    if !has_column(conn, "goals", "target_minutes_total")? {
        conn.execute("ALTER TABLE goals ADD COLUMN target_minutes_total INTEGER", [])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open;

    #[test]
    fn init_creates_goals_and_daily_logs_tables() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        init(&conn).unwrap();

        let table_count: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master
                 WHERE type = 'table' AND name IN ('goals', 'daily_logs')",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(table_count, 2);
    }
}
