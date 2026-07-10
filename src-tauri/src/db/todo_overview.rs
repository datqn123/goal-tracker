use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};

use crate::db::{dates, todo_streak, todo_time_logs, DbResult};
use crate::models::report::StreakInfo;
use crate::models::todo::{TodoDayStat, TodoOverviewReport, TodoStatusCounts};

fn count_assignments(conn: &Connection, from: &str, to: &str, only_done: bool) -> DbResult<u32> {
    let sql = if only_done {
        "SELECT COUNT(*) FROM todo_assignments
         WHERE schedule_date >= ?1 AND schedule_date <= ?2
           AND state = 'done'"
    } else {
        "SELECT COUNT(*) FROM todo_assignments
         WHERE schedule_date >= ?1 AND schedule_date <= ?2
           AND state != 'cancelled'"
    };
    conn.query_row(sql, params![from, to], |row| row.get::<_, i64>(0))
        .map(|n| n as u32)
        .map_err(Into::into)
}

fn day_stat(conn: &Connection, day: NaiveDate) -> DbResult<TodoDayStat> {
    let iso = dates::iso(day);
    let scheduled: u32 = conn
        .query_row(
            "SELECT COUNT(*) FROM todo_assignments
         WHERE schedule_date = ?1 AND state != 'cancelled'",
            params![iso],
            |row| row.get::<_, i64>(0),
        )
        .map(|n| n as u32)?;
    let completed: u32 = conn
        .query_row(
            "SELECT COUNT(*) FROM todo_assignments
         WHERE schedule_date = ?1 AND state = 'done'",
            params![iso],
            |row| row.get::<_, i64>(0),
        )
        .map(|n| n as u32)?;
    Ok(TodoDayStat {
        date: iso,
        scheduled,
        completed,
    })
}

fn workflow_status_counts(conn: &Connection) -> DbResult<TodoStatusCounts> {
    let mut stmt = conn.prepare(
        "SELECT status, COUNT(*) FROM todos
         WHERE status != 'cancelled'
         GROUP BY status",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;

    let mut counts = TodoStatusCounts {
        backlog: 0,
        todo: 0,
        in_progress: 0,
        done: 0,
    };
    for row in rows {
        let (status, n) = row?;
        let n = n as u32;
        match status.as_str() {
            "backlog" => counts.backlog = n,
            "todo" => counts.todo = n,
            "in_progress" => counts.in_progress = n,
            "done" => counts.done = n,
            _ => {}
        }
    }
    Ok(counts)
}

fn high_priority_open_count(conn: &Connection) -> DbResult<u32> {
    conn.query_row(
        "SELECT COUNT(*) FROM todos
         WHERE priority = 'high'
           AND status IN ('backlog', 'todo', 'in_progress')",
        [],
        |row| row.get::<_, i64>(0),
    )
    .map(|n| n as u32)
    .map_err(Into::into)
}

pub fn build(conn: &Connection, today: NaiveDate) -> DbResult<TodoOverviewReport> {
    let today_iso = dates::iso(today);
    let week_from = dates::week_start(today);
    let week_from_iso = dates::iso(week_from);
    let month_from = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).expect("valid");
    let month_from_iso = dates::iso(month_from);
    let year_from = NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("valid");
    let year_from_iso = dates::iso(year_from);

    let scheduled_today = count_assignments(conn, &today_iso, &today_iso, false)?;
    let completed_today = count_assignments(conn, &today_iso, &today_iso, true)?;
    let completed_this_week = count_assignments(conn, &week_from_iso, &today_iso, true)?;
    let completed_this_month = count_assignments(conn, &month_from_iso, &today_iso, true)?;
    let completed_this_year = count_assignments(conn, &year_from_iso, &today_iso, true)?;

    let seconds_week = todo_time_logs::sum_seconds_range(conn, &week_from_iso, &today_iso)?;
    let seconds_month = todo_time_logs::sum_seconds_range(conn, &month_from_iso, &today_iso)?;

    let streak = todo_streak::compute(conn, today)?;

    let mut daily_completion_week = Vec::with_capacity(7);
    for i in 0..7 {
        let day = week_from + Duration::days(i);
        if day > today {
            break;
        }
        daily_completion_week.push(day_stat(conn, day)?);
    }

    let status_counts = workflow_status_counts(conn)?;
    let open_total = status_counts.backlog + status_counts.todo + status_counts.in_progress;
    let in_progress_total = status_counts.in_progress;
    let high_priority_open = high_priority_open_count(conn)?;

    Ok(TodoOverviewReport {
        completed_today,
        scheduled_today,
        completed_this_week,
        completed_this_month,
        completed_this_year,
        minutes_this_week: seconds_week / 60,
        minutes_this_month: seconds_month / 60,
        streak: StreakInfo {
            current: streak.current,
            longest: streak.longest,
        },
        daily_completion_week,
        open_total,
        in_progress_total,
        high_priority_open,
        status_counts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todos};
    use crate::models::todo::{CreateTodoInput, UpdateTodoInput};
    use std::path::Path;

    #[test]
    fn build_reports_workflow_and_priority_totals() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();

        let backlog_high = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Backlog high".into(),
                notes: None,
            },
        )
        .unwrap();
        todos::update_title_notes(
            &conn,
            backlog_high,
            &UpdateTodoInput {
                title: None,
                notes: None,
                priority: Some("high".into()),
            },
        )
        .unwrap();

        let todo_medium = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Todo medium".into(),
                notes: None,
            },
        )
        .unwrap();
        todos::move_to_status(&conn, todo_medium, "todo", &[todo_medium]).unwrap();

        let in_progress_high = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "In progress high".into(),
                notes: None,
            },
        )
        .unwrap();
        todos::update_title_notes(
            &conn,
            in_progress_high,
            &UpdateTodoInput {
                title: None,
                notes: None,
                priority: Some("high".into()),
            },
        )
        .unwrap();
        todos::move_to_status(&conn, in_progress_high, "in_progress", &[in_progress_high]).unwrap();

        let done_low = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Done low".into(),
                notes: None,
            },
        )
        .unwrap();
        todos::update_title_notes(
            &conn,
            done_low,
            &UpdateTodoInput {
                title: None,
                notes: None,
                priority: Some("low".into()),
            },
        )
        .unwrap();
        todos::move_to_status(&conn, done_low, "done", &[done_low]).unwrap();

        let report = build(&conn, today).unwrap();
        assert_eq!(report.open_total, 3);
        assert_eq!(report.in_progress_total, 1);
        assert_eq!(report.high_priority_open, 2);
        assert_eq!(report.status_counts.in_progress, 1);
    }
}
