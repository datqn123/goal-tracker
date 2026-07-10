use chrono::NaiveDate;
use rusqlite::{params, Connection};

use crate::db::streak::StreakCounts;
use crate::db::{dates, DbResult};

fn load_scheduled_day_results(conn: &Connection, today: NaiveDate) -> DbResult<Vec<bool>> {
    let mut stmt = conn.prepare(
        "SELECT
             schedule_date,
             SUM(CASE WHEN state != 'cancelled' THEN 1 ELSE 0 END) AS scheduled,
             SUM(CASE WHEN state != 'cancelled' AND state != 'done' THEN 1 ELSE 0 END) AS incomplete
         FROM todo_assignments
         WHERE schedule_date <= ?1
         GROUP BY schedule_date
         HAVING scheduled > 0
         ORDER BY schedule_date ASC",
    )?;
    let rows = stmt.query_map(params![dates::iso(today)], |row| {
        let incomplete: i64 = row.get(2)?;
        Ok(incomplete == 0)
    })?;
    let mut results = Vec::new();
    for row in rows {
        results.push(row?);
    }
    Ok(results)
}

fn compute_longest(results: &[bool]) -> u32 {
    let mut longest = 0u32;
    let mut run = 0u32;
    for all_done in results {
        if *all_done {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

pub fn compute(conn: &Connection, today: NaiveDate) -> DbResult<StreakCounts> {
    let results = load_scheduled_day_results(conn, today)?;
    let mut current = 0u32;
    for all_done in results.iter().rev() {
        if *all_done {
            current += 1;
        } else {
            break;
        }
    }
    let longest = compute_longest(&results);
    Ok(StreakCounts { current, longest })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todo_assignments, todos};
    use crate::models::todo::CreateTodoInput;
    use std::path::Path;

    #[test]
    fn streak_not_washed_by_moving_pending_off_yesterday() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, id, "2026-07-09").unwrap();
        todo_assignments::schedule(&conn, id, "2026-07-10").unwrap();
        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 0);
    }

    #[test]
    fn streak_skips_empty_and_counts_all_done_days() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let a = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, a, "2026-07-08").unwrap();
        todos::complete_flow(&conn, a, "t").unwrap();

        let b = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "B".into(),
                notes: None,
            },
        )
        .unwrap();
        let c = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "C".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, b, "2026-07-10").unwrap();
        todo_assignments::schedule(&conn, c, "2026-07-10").unwrap();
        todos::complete_flow(&conn, b, "t").unwrap();
        todos::complete_flow(&conn, c, "t").unwrap();

        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 2);
        assert!(s.longest >= 2);
    }

    #[test]
    fn longest_skips_empty_days_when_current_is_broken() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 11).unwrap();

        let first = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "First".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, first, "2026-07-08").unwrap();
        todos::complete_flow(&conn, first, "t").unwrap();

        let second = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Second".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, second, "2026-07-10").unwrap();
        todos::complete_flow(&conn, second, "t").unwrap();

        let pending = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Pending".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, pending, "2026-07-11").unwrap();

        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 0);
        assert_eq!(s.longest, 2);
    }

    #[test]
    fn streak_history_is_not_capped_to_two_years() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 11).unwrap();

        for (title, date) in [("Old", "2022-01-01"), ("Recent", "2026-07-10")] {
            let id = todos::insert(
                &conn,
                &CreateTodoInput {
                    title: title.into(),
                    notes: None,
                },
            )
            .unwrap();
            todo_assignments::schedule(&conn, id, date).unwrap();
            todos::complete_flow(&conn, id, "t").unwrap();
        }

        let pending = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Pending".into(),
                notes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, pending, "2026-07-11").unwrap();

        let s = compute(&conn, today).unwrap();
        assert_eq!(s.current, 0);
        assert_eq!(s.longest, 2);
    }
}
