pub mod daily_logs;
pub mod dates;
pub mod goals;
pub mod overview;
pub mod reading;
pub mod reminder_schedule;
pub mod reminders;
pub mod reports;
pub mod schema;
pub mod settings;
pub mod streak;
pub mod todo_assignments;
pub mod todo_completion_stats;
pub mod todo_overview;
pub mod todo_streak;
pub mod todo_time_logs;
pub mod todos;

use std::path::Path;

use rusqlite::Connection;

#[derive(Debug)]
pub enum DbError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    Logic(String),
}

impl From<rusqlite::Error> for DbError {
    fn from(value: rusqlite::Error) -> Self {
        DbError::Sqlite(value)
    }
}

impl From<std::io::Error> for DbError {
    fn from(value: std::io::Error) -> Self {
        DbError::Io(value)
    }
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DbError::Sqlite(err) => write!(f, "sqlite error: {err}"),
            DbError::Io(err) => write!(f, "io error: {err}"),
            DbError::Logic(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for DbError {}

pub type DbResult<T> = Result<T, DbError>;

pub fn open(path: &Path) -> DbResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(conn)
}
