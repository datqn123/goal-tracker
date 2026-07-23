use chrono::NaiveDate;
use rusqlite::Connection;

use crate::db::streak::{self, StreakCounts};
use crate::db::{todo_completion_stats, DbResult};

pub fn compute(conn: &Connection, today: NaiveDate) -> DbResult<StreakCounts> {
    let counts = todo_completion_stats::load_day_counts(conn)?;
    // BTreeMap keys are already sorted ascending; filter out any future dates.
    let dates: Vec<NaiveDate> = counts
        .keys()
        .copied()
        .filter(|date| *date <= today)
        .collect();
    Ok(StreakCounts {
        current: streak::compute_current_streak(&dates, today),
        longest: streak::compute_longest_streak(&dates),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema};
    use rusqlite::params;
    use std::path::Path;

    fn insert_done(conn: &Connection, title: &str, completed_at: &str) {
        conn.execute(
            "INSERT INTO todos
             (title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
             VALUES (?1, NULL, 'done', 'medium', 0, '2026-01-01T00:00:00Z', ?2, '2026-01-01T00:00:00Z')",
            params![title, completed_at],
        )
        .unwrap();
    }

    fn insert_cancelled(conn: &Connection, title: &str, completed_at: &str) {
        conn.execute(
            "INSERT INTO todos
             (title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
             VALUES (?1, NULL, 'cancelled', 'medium', 0, '2026-01-01T00:00:00Z', ?2, '2026-01-01T00:00:00Z')",
            params![title, completed_at],
        )
        .unwrap();
    }

    #[test]
    fn no_completions_gives_zero_streak() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 0);
        assert_eq!(s.longest, 0);
    }

    #[test]
    fn current_streak_breaks_after_gap_days() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 12).unwrap();
        insert_done(
            &conn,
            "Completed four days ago",
            "2026-07-08T12:00:00+07:00",
        );
        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 0);
    }

    #[test]
    fn streak_breaks_at_empty_past_days() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        // Completed four days ago (gap breaks current streak)
        insert_done(&conn, "A", "2026-07-06T12:00:00+07:00");
        // Two completed today (same day → one streak day)
        insert_done(&conn, "B", "2026-07-10T09:00:00+07:00");
        insert_done(&conn, "C", "2026-07-10T14:00:00+07:00");
        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 1);
        assert_eq!(s.longest, 1);
    }

    #[test]
    fn current_streak_uses_yesterday_when_today_empty() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 11).unwrap();
        insert_done(&conn, "First", "2026-07-09T09:00:00+07:00");
        insert_done(&conn, "Second", "2026-07-10T09:00:00+07:00");
        // No completion on today (07-11); streak uses yesterday
        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 2);
        assert_eq!(s.longest, 2);
    }

    #[test]
    fn streak_history_is_not_capped_to_two_years() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 11).unwrap();
        insert_done(&conn, "Old first", "2022-01-01T09:00:00+07:00");
        insert_done(&conn, "Old second", "2022-01-02T09:00:00+07:00");
        insert_done(&conn, "Recent", "2026-07-10T09:00:00+07:00");
        // current = 1 (uses yesterday 07-10); longest = 2 (2022-01-01..02)
        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 1);
        assert_eq!(s.longest, 2);
    }

    #[test]
    fn streak_uses_distinct_completion_dates_and_ignores_deleted_rows() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        insert_done(&conn, "A", "2026-07-13T09:00:00+07:00");
        insert_done(&conn, "B", "2026-07-13T10:00:00+07:00");
        insert_done(&conn, "C", "2026-07-14T09:00:00+07:00");
        insert_done(&conn, "D", "2026-07-15T09:00:00+07:00");
        insert_cancelled(&conn, "X", "2026-07-12T09:00:00+07:00");

        let counts = compute(&conn, NaiveDate::from_ymd_opt(2026, 7, 15).unwrap()).unwrap();
        assert_eq!(counts.current, 3);
        assert_eq!(counts.longest, 3);
    }
}
