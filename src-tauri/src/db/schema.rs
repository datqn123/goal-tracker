use rusqlite::{Connection, OptionalExtension};

use crate::db::{DbError, DbResult};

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

fn is_legacy_todo_schema(conn: &Connection) -> DbResult<bool> {
    let sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'todos'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(sql.is_some_and(|s| s.contains("'open'") || s.contains("'backlog'")))
}

fn migrate_legacy_todos(conn: &Connection) -> DbResult<()> {
    let priority_expr = if has_column(conn, "todos", "priority")? {
        "COALESCE(priority, 'medium')"
    } else {
        "'medium'"
    };
    let sort_expr = if has_column(conn, "todos", "board_sort_order")? {
        "COALESCE(board_sort_order, 0)"
    } else {
        "0"
    };
    let duration_expr = if has_column(conn, "todos", "estimated_duration_minutes")? {
        "estimated_duration_minutes"
    } else {
        "NULL"
    };
    let snapshot_sql = format!(
        "DROP TABLE IF EXISTS temp.todo_migration_order;
         CREATE TEMP TABLE todo_migration_order AS
         SELECT id,
                CASE WHEN status IN ('open','backlog') THEN 'todo' ELSE status END AS destination_status,
                CASE WHEN status IN ('open','backlog') THEN 1 ELSE 0 END AS legacy_group,
                {sort_expr} AS saved_sort
         FROM todos"
    );
    let copy_sql = format!(
        "INSERT INTO todos_next (id, title, notes, status, priority, estimated_duration_minutes, board_sort_order, created_at, completed_at, updated_at)
         SELECT id, title, notes,
                CASE WHEN status IN ('open','backlog') THEN 'todo' ELSE status END,
                {priority_expr}, {duration_expr}, 0, created_at, completed_at, updated_at
         FROM todos"
    );

    // FK pragma must stay outside the transaction (SQLite restriction).
    conn.pragma_update(None, "foreign_keys", false)?;
    let migration_result = (|| -> DbResult<()> {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(&snapshot_sql)?;
        tx.execute_batch(
            "CREATE TABLE todos_next (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('todo','in_progress','done','cancelled')) DEFAULT 'todo',
                priority TEXT NOT NULL CHECK(priority IN ('high','medium','low')) DEFAULT 'medium',
                estimated_duration_minutes INTEGER,
                board_sort_order INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                updated_at TEXT NOT NULL
            );",
        )?;
        tx.execute(&copy_sql, [])?;
        tx.execute_batch(
            "DROP TABLE todos;
             ALTER TABLE todos_next RENAME TO todos;
             CREATE INDEX idx_todos_status_order ON todos(status, board_sort_order);
             CREATE INDEX idx_todos_priority ON todos(priority);
             WITH numbered AS (
                 SELECT id,
                        ROW_NUMBER() OVER (
                            PARTITION BY destination_status
                            ORDER BY legacy_group, saved_sort, id
                        ) - 1 AS new_sort_order
                 FROM todo_migration_order
             )
             UPDATE todos
             SET board_sort_order = (
                 SELECT new_sort_order FROM numbered WHERE numbered.id = todos.id
             );
             DROP TABLE temp.todo_migration_order;",
        )?;
        let violations: i64 =
            tx.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })?;
        if violations != 0 {
            return Err(DbError::Logic(
                "Todo migration produced foreign-key violations".into(),
            ));
        }
        tx.commit()?;
        Ok(())
    })();

    let restore_result = conn.pragma_update(None, "foreign_keys", true);
    if let Err(error) = migration_result {
        restore_result?;
        return Err(error);
    }
    restore_result?;
    let violations: i64 =
        conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    if violations != 0 {
        return Err(DbError::Logic(
            "Todo migration foreign-key check failed after commit".into(),
        ));
    }
    Ok(())
}

fn ensure_todo_columns_and_indexes(conn: &Connection) -> DbResult<()> {
    if !has_column(conn, "todos", "priority")? {
        conn.execute(
            "ALTER TABLE todos ADD COLUMN priority TEXT NOT NULL DEFAULT 'medium'",
            [],
        )?;
        conn.execute("UPDATE todos SET priority = 'medium'", [])?;
    }
    if !has_column(conn, "todos", "board_sort_order")? {
        conn.execute(
            "ALTER TABLE todos ADD COLUMN board_sort_order INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
    }
    if !has_column(conn, "todos", "estimated_duration_minutes")? {
        conn.execute(
            "ALTER TABLE todos ADD COLUMN estimated_duration_minutes INTEGER",
            [],
        )?;
    }
    conn.execute_batch(
        "
        CREATE INDEX IF NOT EXISTS idx_todos_status_order ON todos(status, board_sort_order);
        CREATE INDEX IF NOT EXISTS idx_todos_priority ON todos(priority);
        ",
    )?;
    Ok(())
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

        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS todos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            notes TEXT,
            status TEXT NOT NULL CHECK(status IN ('todo','in_progress','done','cancelled')) DEFAULT 'todo',
            priority TEXT NOT NULL CHECK(priority IN ('high','medium','low')) DEFAULT 'medium',
            estimated_duration_minutes INTEGER,
            board_sort_order INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            completed_at TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS todo_assignments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            todo_id INTEGER NOT NULL,
            schedule_date TEXT NOT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0,
            state TEXT NOT NULL CHECK(state IN ('pending','done','cancelled')) DEFAULT 'pending',
            is_current INTEGER NOT NULL DEFAULT 0 CHECK(is_current IN (0,1)),
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE,
            UNIQUE(todo_id, schedule_date)
        );
        CREATE INDEX IF NOT EXISTS idx_todo_assignments_date ON todo_assignments(schedule_date);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_todo_one_current
            ON todo_assignments(todo_id) WHERE is_current = 1;

        CREATE TABLE IF NOT EXISTS todo_time_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            todo_id INTEGER NOT NULL,
            log_date TEXT NOT NULL,
            duration_seconds INTEGER NOT NULL DEFAULT 0 CHECK(duration_seconds >= 0),
            created_at TEXT NOT NULL,
            FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_todo_time_logs_todo_date ON todo_time_logs(todo_id, log_date);

        CREATE TABLE IF NOT EXISTS todo_time_log_receipts (
            operation_id TEXT PRIMARY KEY,
            todo_id INTEGER NOT NULL,
            created_at TEXT NOT NULL,
            FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS todo_reminders (
            todo_id INTEGER PRIMARY KEY,
            enabled INTEGER NOT NULL CHECK(enabled IN (0,1)),
            reminder_time TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS goal_reminders (
            goal_id INTEGER PRIMARY KEY,
            enabled INTEGER NOT NULL CHECK(enabled IN (0,1)),
            reminder_time TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (goal_id) REFERENCES goals(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS reminder_occurrences (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            todo_id INTEGER,
            goal_id INTEGER,
            reminder_date TEXT NOT NULL,
            next_fire_at TEXT NOT NULL,
            state TEXT NOT NULL CHECK(state IN ('scheduled','active','snoozed','dismissed','suppressed')),
            snoozed_until TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE,
            FOREIGN KEY (goal_id) REFERENCES goals(id) ON DELETE CASCADE,
            CHECK (
                (todo_id IS NOT NULL AND goal_id IS NULL)
                OR (todo_id IS NULL AND goal_id IS NOT NULL)
            )
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_reminder_occ_todo_date
            ON reminder_occurrences(todo_id, reminder_date) WHERE todo_id IS NOT NULL;
        CREATE UNIQUE INDEX IF NOT EXISTS idx_reminder_occ_goal_date
            ON reminder_occurrences(goal_id, reminder_date) WHERE goal_id IS NOT NULL;
        ",
    )?;

    if !has_column(conn, "goals", "category")? {
        conn.execute(
            "ALTER TABLE goals ADD COLUMN category TEXT NOT NULL DEFAULT 'general'",
            [],
        )?;
    }
    if !has_column(conn, "goals", "target_minutes_total")? {
        conn.execute(
            "ALTER TABLE goals ADD COLUMN target_minutes_total INTEGER",
            [],
        )?;
    }

    if is_legacy_todo_schema(conn)? {
        migrate_legacy_todos(conn)?;
    } else {
        ensure_todo_columns_and_indexes(conn)?;
    }

    crate::db::settings::ensure_defaults(conn)?;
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
                 WHERE type = 'table' AND name IN ('goals', 'daily_logs', 'app_settings')",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(table_count, 3);
    }

    #[test]
    fn init_creates_todo_tables() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        init(&conn).unwrap();
        let n: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table'
                 AND name IN ('todos','todo_assignments','todo_time_logs')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(n, 3);
        let idx: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index'
                 AND name='idx_todo_one_current'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(idx, 1);
        let sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name='todos'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(sql.contains("'todo'"));
        assert!(!sql.contains("'backlog'"));
        assert!(!sql.contains("'open'"));
        assert!(sql.contains("estimated_duration_minutes"));
    }

    #[test]
    fn init_adds_duration_to_existing_modern_schema() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "CREATE TABLE todos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL, notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('todo','in_progress','done','cancelled')),
                priority TEXT NOT NULL DEFAULT 'medium',
                board_sort_order INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL, completed_at TEXT, updated_at TEXT NOT NULL
            );
            INSERT INTO todos VALUES
              (1, 'Existing', NULL, 'todo', 'medium', 0, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00');",
        )
        .unwrap();

        init(&conn).unwrap();
        assert!(has_column(&conn, "todos", "estimated_duration_minutes").unwrap());
        let row: (String, Option<i64>) = conn
            .query_row(
                "SELECT title, estimated_duration_minutes FROM todos WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(row, ("Existing".into(), None));
        init(&conn).unwrap();
        assert!(has_column(&conn, "todos", "estimated_duration_minutes").unwrap());
    }

    #[test]
    fn legacy_rebuild_copies_existing_duration_or_defaults_null() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "CREATE TABLE todos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL, notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('open','done','cancelled')),
                estimated_duration_minutes INTEGER,
                created_at TEXT NOT NULL, completed_at TEXT, updated_at TEXT NOT NULL
            );
            INSERT INTO todos VALUES
              (1, 'Timed', NULL, 'open', 90, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00');",
        )
        .unwrap();

        init(&conn).unwrap();
        let row: (String, Option<i64>) = conn
            .query_row(
                "SELECT status, estimated_duration_minutes FROM todos WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(row, ("todo".into(), Some(90)));
    }

    #[test]
    fn legacy_rebuild_defaults_duration_to_null_when_old_schema_lacks_column() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "CREATE TABLE todos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL, notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('open','done','cancelled')),
                created_at TEXT NOT NULL, completed_at TEXT, updated_at TEXT NOT NULL
            );
            INSERT INTO todos VALUES
              (1, 'Untimed', NULL, 'open', '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00');",
        )
        .unwrap();

        init(&conn).unwrap();
        let duration: Option<i64> = conn
            .query_row(
                "SELECT estimated_duration_minutes FROM todos WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(duration, None);
    }

    #[test]
    fn init_migrates_legacy_todo_statuses_and_priority() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "CREATE TABLE todos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL, notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('open','done','cancelled')),
                created_at TEXT NOT NULL, completed_at TEXT, updated_at TEXT NOT NULL
            );
            INSERT INTO todos VALUES
              (1, 'Open', NULL, 'open', '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00'),
              (2, 'Done', NULL, 'done', '2026-07-10T00:00:00+07:00', '2026-07-10T01:00:00+07:00', '2026-07-10T01:00:00+07:00');",
        )
        .unwrap();

        init(&conn).unwrap();

        let rows: Vec<(i64, String, String, i64)> = conn
            .prepare("SELECT id, status, priority, board_sort_order FROM todos ORDER BY id")
            .unwrap()
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            rows,
            vec![
                (1_i64, "todo".to_owned(), "medium".to_owned(), 0_i64),
                (2_i64, "done".to_owned(), "medium".to_owned(), 0_i64),
            ]
        );
        let fk_violations: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(fk_violations, 0);
    }

    #[test]
    fn init_preserves_assignments_across_legacy_todo_rebuild() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "
            CREATE TABLE todos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL, notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('open','done','cancelled')),
                created_at TEXT NOT NULL, completed_at TEXT, updated_at TEXT NOT NULL
            );
            CREATE TABLE todo_assignments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                todo_id INTEGER NOT NULL,
                schedule_date TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                state TEXT NOT NULL CHECK(state IN ('pending','done','cancelled')) DEFAULT 'pending',
                is_current INTEGER NOT NULL DEFAULT 0 CHECK(is_current IN (0,1)),
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE,
                UNIQUE(todo_id, schedule_date)
            );
            CREATE TABLE todo_time_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                todo_id INTEGER NOT NULL,
                log_date TEXT NOT NULL,
                duration_seconds INTEGER NOT NULL DEFAULT 0 CHECK(duration_seconds >= 0),
                created_at TEXT NOT NULL,
                FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE
            );
            INSERT INTO todos VALUES
              (1, 'Open', NULL, 'open', '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00');
            INSERT INTO todo_assignments VALUES
              (1, 1, '2026-07-10', 0, 'pending', 1, '2026-07-10T00:00:00+07:00', '2026-07-10T00:00:00+07:00');
            INSERT INTO todo_time_logs VALUES
              (1, 1, '2026-07-10', 60, '2026-07-10T00:00:00+07:00');
            ",
        )
        .unwrap();

        init(&conn).unwrap();

        let status: String = conn
            .query_row("SELECT status FROM todos WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(status, "todo");
        let assignment_todo_id: i64 = conn
            .query_row(
                "SELECT todo_id FROM todo_assignments WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(assignment_todo_id, 1);
        let time_log_todo_id: i64 = conn
            .query_row(
                "SELECT todo_id FROM todo_time_logs WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(time_log_todo_id, 1);
        let fk_violations: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(fk_violations, 0);
    }

    #[test]
    fn init_migrates_backlog_schema_and_renumbers_lanes() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "
            CREATE TABLE todos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('backlog','todo','in_progress','done','cancelled')) DEFAULT 'backlog',
                priority TEXT NOT NULL CHECK(priority IN ('high','medium','low')) DEFAULT 'medium',
                board_sort_order INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE todo_assignments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                todo_id INTEGER NOT NULL,
                schedule_date TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                state TEXT NOT NULL CHECK(state IN ('pending','done','cancelled')) DEFAULT 'pending',
                is_current INTEGER NOT NULL DEFAULT 0 CHECK(is_current IN (0,1)),
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE,
                UNIQUE(todo_id, schedule_date)
            );
            CREATE TABLE todo_time_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                todo_id INTEGER NOT NULL,
                log_date TEXT NOT NULL,
                duration_seconds INTEGER NOT NULL DEFAULT 0 CHECK(duration_seconds >= 0),
                created_at TEXT NOT NULL,
                FOREIGN KEY (todo_id) REFERENCES todos(id) ON DELETE CASCADE
            );
            INSERT INTO todos VALUES
              (1, 'Existing todo A', NULL, 'todo', 'medium', 5, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00'),
              (2, 'Existing todo B', NULL, 'todo', 'medium', 5, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00'),
              (3, 'Migrated backlog A', NULL, 'backlog', 'high', 0, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00'),
              (4, 'Migrated backlog B', NULL, 'backlog', 'low', 0, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00'),
              (5, 'Done', NULL, 'done', 'medium', 9, '2026-07-10T00:00:00+07:00', '2026-07-10T01:00:00+07:00', '2026-07-10T01:00:00+07:00');
            INSERT INTO todo_assignments VALUES
              (1, 3, '2026-07-10', 0, 'pending', 1, '2026-07-10T00:00:00+07:00', '2026-07-10T00:00:00+07:00');
            INSERT INTO todo_time_logs VALUES
              (1, 4, '2026-07-10', 120, '2026-07-10T00:00:00+07:00');
            ",
        )
        .unwrap();

        init(&conn).unwrap();

        let rows: Vec<(String, String, i64)> = conn
            .prepare(
                "SELECT status, title, board_sort_order FROM todos
                 ORDER BY CASE status
                     WHEN 'todo' THEN 0
                     WHEN 'in_progress' THEN 1
                     WHEN 'done' THEN 2
                     ELSE 3
                 END, board_sort_order, id",
            )
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            rows,
            vec![
                ("todo".into(), "Existing todo A".into(), 0_i64),
                ("todo".into(), "Existing todo B".into(), 1_i64),
                ("todo".into(), "Migrated backlog A".into(), 2_i64),
                ("todo".into(), "Migrated backlog B".into(), 3_i64),
                ("done".into(), "Done".into(), 0_i64),
            ]
        );
        let assignment_todo_id: i64 = conn
            .query_row(
                "SELECT todo_id FROM todo_assignments WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(assignment_todo_id, 3);
        let time_log_todo_id: i64 = conn
            .query_row(
                "SELECT todo_id FROM todo_time_logs WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(time_log_todo_id, 4);
        let foreign_key_violations: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(foreign_key_violations, 0);
    }

    #[test]
    fn init_retries_safely_when_temp_migration_order_already_exists() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        conn.execute_batch(
            "
            CREATE TABLE todos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                notes TEXT,
                status TEXT NOT NULL CHECK(status IN ('backlog','todo','in_progress','done','cancelled')) DEFAULT 'backlog',
                priority TEXT NOT NULL CHECK(priority IN ('high','medium','low')) DEFAULT 'medium',
                board_sort_order INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                updated_at TEXT NOT NULL
            );
            INSERT INTO todos VALUES
              (1, 'A', NULL, 'todo', 'medium', 0, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00'),
              (2, 'B', NULL, 'backlog', 'medium', 0, '2026-07-10T00:00:00+07:00', NULL, '2026-07-10T00:00:00+07:00');
            CREATE TEMP TABLE todo_migration_order (id INTEGER);
            INSERT INTO todo_migration_order VALUES (999);
            ",
        )
        .unwrap();

        init(&conn).unwrap();

        let orders: Vec<(i64, i64)> = conn
            .prepare(
                "SELECT id, board_sort_order FROM todos WHERE status = 'todo' ORDER BY board_sort_order",
            )
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(orders, vec![(1, 0), (2, 1)]);
    }

    #[test]
    fn init_creates_reminder_tables_and_indexes() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        init(&conn).unwrap();

        let tables: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table'
                 AND name IN ('todo_reminders','goal_reminders','reminder_occurrences')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 3);

        let indexes: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index'
                 AND name IN ('idx_reminder_occ_todo_date','idx_reminder_occ_goal_date')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(indexes, 2);

        let occ_sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name='reminder_occurrences'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(occ_sql.contains("scheduled"));
        assert!(occ_sql.contains("suppressed"));
        assert!(occ_sql.contains("todo_id IS NOT NULL AND goal_id IS NULL"));
    }

    #[test]
    fn init_reminder_tables_is_idempotent() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        init(&conn).unwrap();
        init(&conn).unwrap();

        let tables: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table'
                 AND name IN ('todo_reminders','goal_reminders','reminder_occurrences')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 3);
    }

    #[test]
    fn reminder_rows_cascade_when_owner_deleted() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        init(&conn).unwrap();
        let ts = "2026-07-18T00:00:00+07:00";

        conn.execute(
            "INSERT INTO todos (id, title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
             VALUES (1, 'T', NULL, 'todo', 'medium', 0, ?1, NULL, ?1)",
            [ts],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO goals (id, title, description, start_date, end_date, created_at, category)
             VALUES (1, 'G', NULL, '2026-07-01', '2026-07-31', ?1, 'general')",
            [ts],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO todo_reminders (todo_id, enabled, reminder_time, created_at, updated_at)
             VALUES (1, 1, '09:00', ?1, ?1)",
            [ts],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO goal_reminders (goal_id, enabled, reminder_time, created_at, updated_at)
             VALUES (1, 1, '09:00', ?1, ?1)",
            [ts],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO reminder_occurrences
             (todo_id, goal_id, reminder_date, next_fire_at, state, snoozed_until, created_at, updated_at)
             VALUES (1, NULL, '2026-07-18', ?1, 'scheduled', NULL, ?1, ?1)",
            [ts],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO reminder_occurrences
             (todo_id, goal_id, reminder_date, next_fire_at, state, snoozed_until, created_at, updated_at)
             VALUES (NULL, 1, '2026-07-18', ?1, 'scheduled', NULL, ?1, ?1)",
            [ts],
        )
        .unwrap();

        conn.execute("DELETE FROM todos WHERE id = 1", []).unwrap();
        conn.execute("DELETE FROM goals WHERE id = 1", []).unwrap();

        let todo_reminder_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM todo_reminders", [], |row| row.get(0))
            .unwrap();
        let goal_reminder_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM goal_reminders", [], |row| row.get(0))
            .unwrap();
        let occ_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM reminder_occurrences", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(todo_reminder_count, 0);
        assert_eq!(goal_reminder_count, 0);
        assert_eq!(occ_count, 0);
    }
}
