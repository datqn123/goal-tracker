use std::collections::HashSet;

use chrono::{Duration, NaiveDate};
use rusqlite::Connection;

use crate::db::DbResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreakCounts {
    pub current: u32,
    pub longest: u32,
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

fn fetch_done_dates(conn: &Connection, goal_id: i64) -> DbResult<Vec<NaiveDate>> {
    let mut stmt = conn.prepare(
        "SELECT log_date FROM daily_logs
         WHERE goal_id = ?1 AND status = 'done'
         ORDER BY log_date ASC",
    )?;

    let dates = stmt
        .query_map([goal_id], |row| row.get::<_, String>(0))?
        .filter_map(|row| row.ok().and_then(|value| parse_date(&value)))
        .collect();

    Ok(dates)
}

pub fn compute_longest_streak(dates: &[NaiveDate]) -> u32 {
    if dates.is_empty() {
        return 0;
    }

    let mut longest = 1;
    let mut current = 1;

    for index in 1..dates.len() {
        if dates[index] == dates[index - 1] + Duration::days(1) {
            current += 1;
            longest = longest.max(current);
        } else if dates[index] != dates[index - 1] {
            current = 1;
        }
    }

    longest
}

pub fn compute_current_streak(dates: &[NaiveDate], today: NaiveDate) -> u32 {
    if dates.is_empty() {
        return 0;
    }

    let done_days: HashSet<NaiveDate> = dates.iter().copied().collect();
    let yesterday = today - Duration::days(1);

    let mut cursor = if done_days.contains(&today) {
        today
    } else if done_days.contains(&yesterday) {
        yesterday
    } else {
        return 0;
    };

    let mut streak = 0;
    while done_days.contains(&cursor) {
        streak += 1;
        cursor -= Duration::days(1);
    }

    streak
}

pub fn get_streak_info(
    conn: &Connection,
    goal_id: i64,
    today: NaiveDate,
) -> DbResult<StreakCounts> {
    let dates = fetch_done_dates(conn, goal_id)?;

    Ok(StreakCounts {
        current: compute_current_streak(&dates, today),
        longest: compute_longest_streak(&dates),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema};

    fn setup_goal_with_logs(logs: &[(&str, &str)]) -> (rusqlite::Connection, i64) {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        conn.execute(
            "INSERT INTO goals (title, description, start_date, end_date, created_at)
             VALUES ('Test', NULL, '2026-01-01', '2026-12-31', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();

        let goal_id = conn.last_insert_rowid();
        let timestamp = "2026-01-01T00:00:00Z";

        for (log_date, status) in logs {
            conn.execute(
                "INSERT INTO daily_logs
                 (goal_id, log_date, status, note, duration_minutes, created_at, updated_at)
                 VALUES (?1, ?2, ?3, NULL, 0, ?4, ?4)",
                rusqlite::params![goal_id, log_date, status, timestamp],
            )
            .unwrap();
        }

        (conn, goal_id)
    }

    #[test]
    fn longest_streak_counts_consecutive_done_days() {
        let dates = vec![
            NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 2).unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 3).unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 5).unwrap(),
        ];

        assert_eq!(compute_longest_streak(&dates), 3);
    }

    #[test]
    fn current_streak_uses_yesterday_when_today_not_logged() {
        let dates = vec![
            NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 2).unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 3).unwrap(),
        ];
        let today = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();

        assert_eq!(compute_current_streak(&dates, today), 3);
    }

    #[test]
    fn skipped_day_breaks_current_streak() {
        let (conn, goal_id) = setup_goal_with_logs(&[
            ("2026-07-01", "done"),
            ("2026-07-02", "done"),
            ("2026-07-03", "skipped"),
        ]);
        let today = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();

        let streak = get_streak_info(&conn, goal_id, today).unwrap();
        assert_eq!(streak.current, 0);
        assert_eq!(streak.longest, 2);
    }

    #[test]
    fn gap_breaks_longest_streak() {
        let (conn, goal_id) = setup_goal_with_logs(&[
            ("2026-07-01", "done"),
            ("2026-07-02", "done"),
            ("2026-07-04", "done"),
        ]);
        let today = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();

        let streak = get_streak_info(&conn, goal_id, today).unwrap();
        assert_eq!(streak.current, 1);
        assert_eq!(streak.longest, 2);
    }

    #[test]
    fn five_day_streak_is_current_and_longest() {
        let (conn, goal_id) = setup_goal_with_logs(&[
            ("2026-07-01", "done"),
            ("2026-07-02", "done"),
            ("2026-07-03", "done"),
            ("2026-07-04", "done"),
            ("2026-07-05", "done"),
        ]);
        let today = NaiveDate::from_ymd_opt(2026, 7, 5).unwrap();

        let streak = get_streak_info(&conn, goal_id, today).unwrap();
        assert_eq!(streak.current, 5);
        assert_eq!(streak.longest, 5);
    }
}
