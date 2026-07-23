use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};
use std::collections::BTreeMap;

use crate::db::{
    dates, todo_assignments, todo_completion_stats, todo_streak, todo_time_logs, DbResult,
};
use crate::models::report::StreakInfo;
use crate::models::todo::{TodoDayStat, TodoOverviewReport, TodoStatusCounts};

fn count_scheduled(conn: &Connection, from: &str, to: &str) -> DbResult<u32> {
    let sql = format!(
        "{} SELECT COUNT(*) FROM reportable_day_items
         WHERE schedule_date >= ?1 AND schedule_date <= ?2",
        todo_assignments::REPORTABLE_DAY_ITEMS_CTE
    );
    conn.query_row(&sql, params![from, to], |row| row.get::<_, i64>(0))
        .map(|n| n as u32)
        .map_err(Into::into)
}

fn day_stat(
    conn: &Connection,
    day: NaiveDate,
    completion_counts: &BTreeMap<NaiveDate, u32>,
) -> DbResult<TodoDayStat> {
    let iso = dates::iso(day);
    let scheduled_sql = format!(
        "{}
         SELECT COUNT(*) FROM reportable_day_items WHERE schedule_date = ?1",
        todo_assignments::REPORTABLE_DAY_ITEMS_CTE
    );
    let scheduled: u32 = conn
        .query_row(&scheduled_sql, params![iso], |row| row.get::<_, i64>(0))
        .map(|n| n as u32)?;
    let completed = completion_counts.get(&day).copied().unwrap_or(0);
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
        todo: 0,
        in_progress: 0,
        done: 0,
    };
    for row in rows {
        let (status, n) = row?;
        let n = n as u32;
        match status.as_str() {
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
           AND status IN ('todo', 'in_progress')",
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

    let completion_counts = todo_completion_stats::load_day_counts(conn)?;
    let completed_today = todo_completion_stats::count_range(&completion_counts, today, today);
    let completed_this_week =
        todo_completion_stats::count_range(&completion_counts, week_from, today);
    let completed_this_month =
        todo_completion_stats::count_range(&completion_counts, month_from, today);
    let completed_this_year =
        todo_completion_stats::count_range(&completion_counts, year_from, today);

    let scheduled_today = count_scheduled(conn, &today_iso, &today_iso)?;

    let seconds_week = todo_time_logs::sum_seconds_range(conn, &week_from_iso, &today_iso)?;
    let seconds_month = todo_time_logs::sum_seconds_range(conn, &month_from_iso, &today_iso)?;

    let streak = todo_streak::compute(conn, today)?;

    // Calendar week: Monday → today (may be fewer than 7 columns early in the week).
    let mut daily_completion_week = Vec::new();
    let mut day = week_from;
    while day <= today {
        daily_completion_week.push(day_stat(conn, day, &completion_counts)?);
        day += Duration::days(1);
    }

    let mut daily_completion_month = Vec::new();
    let mut day = month_from;
    while day <= today {
        daily_completion_month.push(day_stat(conn, day, &completion_counts)?);
        day += Duration::days(1);
    }

    let status_counts = workflow_status_counts(conn)?;
    let open_total = status_counts.todo + status_counts.in_progress;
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
        daily_completion_month,
        open_total,
        in_progress_total,
        high_priority_open,
        status_counts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todo_assignments, todos};
    use crate::models::todo::{CreateTodoInput, UpdateTodoInput};
    use std::path::Path;

    #[test]
    fn build_reports_workflow_and_priority_totals() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();

        let todo_high = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Todo high".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todos::update_title_notes(
            &conn,
            todo_high,
            &UpdateTodoInput {
                title: None,
                notes: None,
                priority: Some("high".into()),
                schedule_date: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap();

        let in_progress_medium = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "In progress medium".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todos::move_to_status(
            &conn,
            in_progress_medium,
            "in_progress",
            &[in_progress_medium],
        )
        .unwrap();

        let done_low = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Done low".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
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
                schedule_date: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap();
        todos::move_to_status(&conn, done_low, "done", &[done_low]).unwrap();

        let report = build(&conn, today).unwrap();
        assert_eq!(report.open_total, 2);
        assert_eq!(report.in_progress_total, 1);
        assert_eq!(report.high_priority_open, 1);
        assert_eq!(report.status_counts.todo, 1);
        assert_eq!(report.status_counts.in_progress, 1);
        assert_eq!(report.status_counts.done, 1);
    }

    #[test]
    fn build_reports_calendar_week_monday_through_today() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        // Wednesday
        let today = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();

        let monday_done = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Monday".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, monday_done, "2026-07-13").unwrap();
        todos::complete_flow(&conn, monday_done, "2026-07-13T10:00:00+07:00").unwrap();

        let today_pending = todo_assignments::create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Today".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "2026-07-15",
        )
        .unwrap();

        let previous_sunday_done = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Previous".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, previous_sunday_done, "2026-07-12").unwrap();
        todos::complete_flow(&conn, previous_sunday_done, "2026-07-12T10:00:00+07:00").unwrap();

        let report = build(&conn, today).unwrap();
        assert_eq!(report.scheduled_today, 1);
        assert_eq!(report.completed_today, 0);
        assert_eq!(report.completed_this_week, 1);
        assert_eq!(
            report
                .daily_completion_week
                .iter()
                .map(|day| day.date.as_str())
                .collect::<Vec<_>>(),
            vec!["2026-07-13", "2026-07-14", "2026-07-15",]
        );
        assert!(!report
            .daily_completion_week
            .iter()
            .any(|day| day.date == "2026-07-12"));
        assert!(report
            .daily_completion_week
            .iter()
            .any(|day| { day.date == "2026-07-15" && day.scheduled == 1 && day.completed == 0 }));
        assert_eq!(today_pending.schedule_date.as_deref(), Some("2026-07-15"));
    }

    #[test]
    fn build_reports_calendar_month_from_first_day_through_today() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();

        let late_completion = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Late month completion".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        todo_assignments::schedule(&conn, late_completion, "2026-07-01").unwrap();
        todos::complete_flow(&conn, late_completion, "2026-07-03T10:00:00+07:00").unwrap();

        let scheduled_today = todo_assignments::create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Scheduled today".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "2026-07-15",
        )
        .unwrap();

        let report = build(&conn, today).unwrap();
        assert_eq!(report.daily_completion_month.len(), 15);
        assert_eq!(report.daily_completion_month.first().unwrap().date, "2026-07-01");
        assert_eq!(report.daily_completion_month.last().unwrap().date, "2026-07-15");
        assert_eq!(
            report
                .daily_completion_month
                .iter()
                .find(|day| day.date == "2026-07-01")
                .unwrap()
                .scheduled,
            1
        );
        assert_eq!(
            report
                .daily_completion_month
                .iter()
                .find(|day| day.date == "2026-07-03")
                .unwrap()
                .completed,
            1
        );
        let empty_day = report
            .daily_completion_month
            .iter()
            .find(|day| day.date == "2026-07-02")
            .unwrap();
        assert_eq!(empty_day.scheduled, 0);
        assert_eq!(empty_day.completed, 0);
        assert_eq!(
            report
                .daily_completion_month
                .iter()
                .find(|day| day.date == "2026-07-15")
                .unwrap()
                .scheduled,
            1
        );
        assert_eq!(scheduled_today.schedule_date.as_deref(), Some("2026-07-15"));

        let payload = serde_json::to_value(&report).unwrap();
        assert!(payload.get("dailyCompletionMonth").is_some());
        assert!(payload.get("daily_completion_month").is_none());
    }

    #[test]
    fn build_reports_calendar_month_on_first_day_has_one_day() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();

        let report = build(&conn, today).unwrap();
        assert_eq!(report.daily_completion_month.len(), 1);
        assert_eq!(report.daily_completion_month[0].date, "2026-07-01");
        assert_eq!(report.daily_completion_month[0].scheduled, 0);
        assert_eq!(report.daily_completion_month[0].completed, 0);
    }

    #[test]
    fn build_counts_legacy_unscheduled_completions_and_ignores_cancelled_pending_work() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 12).unwrap();

        for title in ["Legacy done A", "Legacy done B"] {
            let id = todos::insert(
                &conn,
                &CreateTodoInput {
                    title: title.into(),
                    notes: None,
                    priority: None,
                    status: None,
                    reminder_enabled: None,
                    reminder_time: None,
                    estimated_duration_minutes: None,
                },
            )
            .unwrap();
            todos::complete_flow(&conn, id, "2026-07-12T12:00:00+07:00").unwrap();
        }

        let cancelled = todo_assignments::create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Cancelled experiment".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "2026-07-12",
        )
        .unwrap();
        todos::cancel_flow(&conn, cancelled.id, "2026-07-12").unwrap();

        let report = build(&conn, today).unwrap();

        assert_eq!(report.scheduled_today, 2);
        assert_eq!(report.completed_today, 2);
        assert_eq!(report.completed_this_week, 2);
        assert_eq!(report.streak.current, 1);
        assert_eq!(report.streak.longest, 1);
        assert!(report
            .daily_completion_week
            .iter()
            .any(|day| { day.date == "2026-07-12" && day.scheduled == 2 && day.completed == 2 }));
    }

    #[test]
    fn build_counts_soft_deleted_done_assignment_once() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 12).unwrap();
        let done = todo_assignments::create_scheduled(
            &conn,
            &CreateTodoInput {
                title: "Completed then hidden".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
            "2026-07-12",
        )
        .unwrap();
        todos::complete_flow(&conn, done.id, "2026-07-12T12:00:00+07:00").unwrap();
        todos::delete_or_soft(&conn, done.id, "2026-07-12").unwrap();

        let report = build(&conn, today).unwrap();

        // After soft-delete the todo status becomes 'cancelled'; load_day_counts
        // only counts status='done' rows, so all completed metrics are zero.
        assert_eq!(report.scheduled_today, 1);
        assert_eq!(report.completed_today, 0);
        assert_eq!(report.streak.current, 0);
        assert_eq!(report.streak.longest, 0);
    }

    #[test]
    fn build_overview_uses_completion_date_not_schedule_date() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        // Wednesday
        let today = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();

        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "Late completion".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();
        // Scheduled a week ago but actually completed today
        todo_assignments::schedule(&conn, id, "2026-07-06").unwrap();
        todos::complete_flow(&conn, id, "2026-07-15T09:00:00+07:00").unwrap();

        let report = build(&conn, today).unwrap();

        assert_eq!(report.completed_today, 1);
        assert_eq!(report.completed_this_week, 1);
        // Schedule was on 2026-07-06, not today
        assert_eq!(report.scheduled_today, 0);
        assert_eq!(
            report
                .daily_completion_week
                .iter()
                .find(|day| day.date == "2026-07-15")
                .unwrap()
                .completed,
            1
        );
    }
}
