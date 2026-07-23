use std::collections::BTreeMap;

use chrono::{DateTime, Months, NaiveDate};
use rusqlite::Connection;

use crate::db::{dates, DbError, DbResult};
use crate::models::todo::{TodoCompletionDay, TodoCompletionReport};

pub(crate) fn load_day_counts(conn: &Connection) -> DbResult<BTreeMap<NaiveDate, u32>> {
    let mut stmt = conn.prepare(
        "SELECT completed_at FROM todos
         WHERE status = 'done' AND completed_at IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut counts = BTreeMap::new();
    for row in rows {
        let raw = row?;
        if let Ok(timestamp) = DateTime::parse_from_rfc3339(&raw) {
            *counts.entry(timestamp.date_naive()).or_insert(0) += 1;
        }
    }
    Ok(counts)
}

pub(crate) fn count_range(
    counts: &BTreeMap<NaiveDate, u32>,
    from: NaiveDate,
    to: NaiveDate,
) -> u32 {
    counts.range(from..=to).map(|(_, count)| *count).sum()
}

fn rolling_range_start(today: NaiveDate) -> DbResult<NaiveDate> {
    today
        .checked_sub_months(Months::new(12))
        .and_then(|date| date.succ_opt())
        .ok_or_else(|| DbError::Logic("Không tính được cửa sổ completion 12 tháng".into()))
}

pub fn build(conn: &Connection, today: NaiveDate) -> DbResult<TodoCompletionReport> {
    let counts = load_day_counts(conn)?;
    let range_start = rolling_range_start(today)?;
    let week_start = dates::week_start(today);
    let mut daily_completions = Vec::new();
    let mut day = range_start;
    while day <= today {
        daily_completions.push(TodoCompletionDay {
            date: dates::iso(day),
            completed: counts.get(&day).copied().unwrap_or(0),
        });
        day = day
            .succ_opt()
            .ok_or_else(|| DbError::Logic("Ngày completion vượt miền hợp lệ".into()))?;
    }
    Ok(TodoCompletionReport {
        completed_this_week: count_range(&counts, week_start, today),
        range_start: dates::iso(range_start),
        range_end: dates::iso(today),
        daily_completions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema};
    use rusqlite::params;
    use std::path::Path;

    fn insert_todo(conn: &Connection, title: &str, status: &str, completed_at: Option<&str>) {
        conn.execute(
            "INSERT INTO todos
             (title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
             VALUES (?1, NULL, ?2, 'medium', 0, '2026-01-01T00:00:00Z', ?3, '2026-01-01T00:00:00Z')",
            params![title, status, completed_at],
        )
        .unwrap();
    }

    #[test]
    fn counts_only_current_done_with_valid_embedded_offset_day() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        insert_todo(&conn, "valid", "done", Some("2026-07-12T00:30:00+14:00"));
        insert_todo(
            &conn,
            "deleted",
            "cancelled",
            Some("2026-07-12T09:00:00+07:00"),
        );
        insert_todo(&conn, "stale", "todo", Some("2026-07-12T10:00:00+07:00"));
        insert_todo(&conn, "missing", "done", None);
        insert_todo(&conn, "invalid", "done", Some("not-a-timestamp"));

        let counts = load_day_counts(&conn).unwrap();
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[&NaiveDate::from_ymd_opt(2026, 7, 12).unwrap()], 1);
        assert!(!counts.contains_key(&NaiveDate::from_ymd_opt(2026, 7, 11).unwrap()));
    }

    #[test]
    fn report_week_and_12_month_window() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        // Boundary: outside range (range_start = 2025-07-19)
        insert_todo(&conn, "outside", "done", Some("2025-07-18T12:00:00+07:00"));
        // First day in range
        insert_todo(&conn, "first", "done", Some("2025-07-19T12:00:00+07:00"));
        // This week: Monday 2026-07-13
        insert_todo(&conn, "monday", "done", Some("2026-07-13T12:00:00+07:00"));
        // Today: 2026-07-18
        insert_todo(&conn, "today", "done", Some("2026-07-18T12:00:00+07:00"));
        // Future: outside range
        insert_todo(&conn, "future", "done", Some("2026-07-19T12:00:00+07:00"));

        let today = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let report = build(&conn, today).unwrap();

        assert_eq!(report.range_start, "2025-07-19");
        assert_eq!(report.range_end, "2026-07-18");
        assert_eq!(report.daily_completions.first().unwrap().date, "2025-07-19");
        assert_eq!(report.daily_completions.last().unwrap().date, "2026-07-18");
        assert_eq!(report.completed_this_week, 2);
        assert!(report
            .daily_completions
            .iter()
            .any(|day| day.completed == 0));
    }
}
