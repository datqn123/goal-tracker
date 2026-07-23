use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};

use crate::db::DbResult;
use crate::models::goal::compute_status;
use crate::models::reading::{ReadingDailyMinutes, ReadingOverviewReport};
use crate::models::report::StreakInfo;

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn week_start(today: NaiveDate) -> NaiveDate {
    let weekday = today.weekday().num_days_from_monday() as i64;
    today - Duration::days(weekday)
}

fn reading_goal_ids(conn: &Connection) -> DbResult<Vec<i64>> {
    let mut stmt = conn.prepare("SELECT id FROM goals WHERE category = 'reading'")?;
    let ids = stmt
        .query_map([], |row| row.get(0))?
        .filter_map(|r| r.ok())
        .collect();
    Ok(ids)
}

fn load_done_dates(conn: &Connection, goal_ids: &[i64]) -> DbResult<Vec<String>> {
    if goal_ids.is_empty() {
        return Ok(vec![]);
    }
    let mut dates = Vec::new();
    for goal_id in goal_ids {
        let mut stmt = conn.prepare(
            "SELECT log_date FROM daily_logs
             WHERE goal_id = ?1 AND status = 'done'",
        )?;
        let rows = stmt.query_map(params![goal_id], |row| row.get(0))?;
        for row in rows {
            if let Ok(date) = row {
                dates.push(date);
            }
        }
    }
    dates.sort();
    dates.dedup();
    Ok(dates)
}

fn compute_union_streak(today: NaiveDate, done_dates: &[String]) -> StreakInfo {
    let set: std::collections::HashSet<&str> = done_dates.iter().map(|s| s.as_str()).collect();

    let mut current = 0u32;
    let mut cursor = today;
    loop {
        let d = iso(cursor);
        if set.contains(d.as_str()) {
            current += 1;
            cursor -= Duration::days(1);
        } else {
            break;
        }
    }

    // Longest streak: walk days in order using set membership.
    let mut longest = 0u32;
    let mut run = 0u32;
    // Start from Jan 1 of current year for bounded scan.
    let year_start = NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("valid year");
    let mut day = year_start;
    while day <= today {
        let d = iso(day);
        if set.contains(d.as_str()) {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
        day += Duration::days(1);
    }

    StreakInfo { current, longest }
}

pub fn build_overview(conn: &Connection, today: NaiveDate) -> DbResult<ReadingOverviewReport> {
    let mut stmt = conn.prepare(
        "SELECT id, start_date, end_date
         FROM goals
         WHERE category = 'reading'",
    )?;
    let mut rows = stmt.query([])?;
    let mut in_progress = 0u32;
    let mut completed = 0u32;
    while let Some(row) = rows.next()? {
        let start_date: String = row.get(1)?;
        let end_date: String = row.get(2)?;
        let status = compute_status(&start_date, &end_date, today);
        if status == "completed" {
            completed += 1;
        } else {
            in_progress += 1;
        }
    }

    let week_from = week_start(today);
    let week_from_iso = iso(week_from);
    let today_iso = iso(today);

    let month_from = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).expect("valid");
    let month_from_iso = iso(month_from);

    let goal_ids = reading_goal_ids(conn)?;

    let mut minutes_week = 0i64;
    let mut minutes_month = 0i64;
    for goal_id in &goal_ids {
        minutes_week += conn.query_row(
            "SELECT COALESCE(SUM(duration_minutes), 0)
             FROM daily_logs
             WHERE goal_id = ?1 AND log_date >= ?2 AND log_date <= ?3 AND status = 'done'",
            params![goal_id, week_from_iso, today_iso],
            |row| row.get::<_, i64>(0),
        )?;
        minutes_month += conn.query_row(
            "SELECT COALESCE(SUM(duration_minutes), 0)
             FROM daily_logs
             WHERE goal_id = ?1 AND log_date >= ?2 AND log_date <= ?3 AND status = 'done'",
            params![goal_id, month_from_iso, today_iso],
            |row| row.get::<_, i64>(0),
        )?;
    }

    let mut daily_minutes_week = Vec::new();
    let mut day = week_from;
    while day <= today {
        let d_iso = iso(day);
        let mut minutes = 0i64;
        for goal_id in &goal_ids {
            minutes += conn.query_row(
                "SELECT COALESCE(SUM(duration_minutes), 0)
                 FROM daily_logs
                 WHERE goal_id = ?1 AND log_date = ?2 AND status = 'done'",
                params![goal_id, d_iso],
                |row| row.get::<_, i64>(0),
            )?;
        }
        daily_minutes_week.push(ReadingDailyMinutes {
            date: d_iso,
            minutes,
        });
        day += Duration::days(1);
    }

    let done_dates = load_done_dates(conn, &goal_ids)?;
    let streak = compute_union_streak(today, &done_dates);

    Ok(ReadingOverviewReport {
        books_completed: completed,
        books_in_progress: in_progress,
        minutes_this_week: minutes_week,
        minutes_this_month: minutes_month,
        streak,
        daily_minutes_week,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{goals, open, schema};
    use crate::models::daily_log::UpsertDailyLogInput;
    use crate::models::goal::CreateGoalInput;

    #[test]
    fn overview_counts_reading_books_and_minutes() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let book_id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "Sapiens".to_string(),
                description: None,
                start_date: "2026-07-01".to_string(),
                end_date: "2026-12-31".to_string(),
                category: Some("reading".to_string()),
                target_minutes_total: Some(600),
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap();

        crate::db::daily_logs::upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id: book_id,
                log_date: "2026-07-05".to_string(),
                status: "done".to_string(),
                note: None,
                duration_minutes: Some(45),
            },
        )
        .unwrap();

        let today = NaiveDate::from_ymd_opt(2026, 7, 5).unwrap();
        let report = build_overview(&conn, today).unwrap();

        assert_eq!(report.books_in_progress, 1);
        assert_eq!(report.books_completed, 0);
        assert_eq!(report.minutes_this_week, 45);
        assert_eq!(report.minutes_this_month, 45);
        assert_eq!(report.streak.current, 1);
    }
}
