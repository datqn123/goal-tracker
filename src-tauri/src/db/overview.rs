use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};

use crate::db::daily_logs::LogIndex;
use crate::db::dates::{in_range, month_bounds};
use crate::db::goals::{self, list};
use crate::db::streak;
use crate::db::DbResult;
use crate::models::goal::{
    days_in_range, days_remaining, parse_date, to_goal, GoalRecord, UpdateGoalInput,
};
use crate::models::overview::{GoalOverviewCard, GoalSummary, OverviewReport};
use crate::models::report::{DayCell, StreakInfo, WeekStat};

fn log_is_done(index: &LogIndex, goal_id: i64, date: &str) -> bool {
    index.get(&(goal_id, date.to_string())).map(|s| s.as_str()) == Some("done")
}

fn log_status(index: &LogIndex, goal_id: i64, date: &str) -> Option<String> {
    index.get(&(goal_id, date.to_string())).cloned()
}

fn goal_progress(
    record: &GoalRecord,
    today: NaiveDate,
    index: &LogIndex,
) -> (u32, u32, u32, u32, u32, i32) {
    // (done, total, missed, future, percent, remaining)
    let start = parse_date(&record.start_date).unwrap_or(today);
    let end = parse_date(&record.end_date).unwrap_or(today);
    let total = if end >= start {
        days_in_range(start, end)
    } else {
        0
    };

    let start_str = start.format("%Y-%m-%d").to_string();
    let end_str = end.format("%Y-%m-%d").to_string();
    let done = if total == 0 {
        0
    } else {
        index
            .iter()
            .filter(|((gid, date), status)| {
                *gid == record.id
                    && *status == "done"
                    && date.as_str() >= start_str.as_str()
                    && date.as_str() <= end_str.as_str()
            })
            .count() as u32
    };

    let (missed, future) = if total == 0 {
        (0, 0)
    } else if today < start {
        (0, total)
    } else {
        let elapsed_end = end.min(today);
        let elapsed = days_in_range(start, elapsed_end);
        let elapsed_end_str = elapsed_end.format("%Y-%m-%d").to_string();
        let done_in_elapsed = index
            .iter()
            .filter(|((gid, date), status)| {
                *gid == record.id
                    && *status == "done"
                    && date.as_str() >= start_str.as_str()
                    && date.as_str() <= elapsed_end_str.as_str()
            })
            .count() as u32;
        let missed = elapsed.saturating_sub(done_in_elapsed);
        let future = if today >= end {
            0
        } else {
            days_in_range(today + Duration::days(1), end)
        };
        (missed, future)
    };

    let percent = if total == 0 {
        0
    } else {
        ((done as f64 / total as f64) * 100.0).round() as u32
    };
    let remaining = days_remaining(&record.end_date, today);
    (done, total, missed, future, percent.min(100), remaining)
}

fn week_start(today: NaiveDate) -> NaiveDate {
    let weekday = today.weekday().num_days_from_monday() as i64;
    today - Duration::days(weekday)
}

fn reading_minutes(conn: &Connection, goal_id: i64, from: &str, to: &str) -> DbResult<i64> {
    conn.query_row(
        "SELECT COALESCE(SUM(duration_minutes), 0)
         FROM daily_logs
         WHERE goal_id = ?1 AND log_date >= ?2 AND log_date <= ?3 AND status = 'done'",
        params![goal_id, from, to],
        |row| row.get::<_, i64>(0),
    )
    .map_err(Into::into)
}

fn reading_progress_percent(minutes_read: i64, target: Option<i64>, fallback: u32) -> u32 {
    let Some(target) = target.filter(|t| *t > 0) else {
        return fallback;
    };
    (((minutes_read as f64 / target as f64) * 100.0).round() as u32).min(100)
}

pub fn list_summaries(conn: &Connection, today: NaiveDate) -> DbResult<Vec<GoalSummary>> {
    let records = list(conn)?;
    let year_start = NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("valid year");
    let from = year_start.format("%Y-%m-%d").to_string();
    let to = today.format("%Y-%m-%d").to_string();
    let index = crate::db::daily_logs::load_index_for_range(conn, &from, &to)?;
    summaries_from_records(conn, &records, today, &index)
}

fn summaries_from_records(
    conn: &Connection,
    records: &[GoalRecord],
    today: NaiveDate,
    index: &LogIndex,
) -> DbResult<Vec<GoalSummary>> {
    let mut summaries = Vec::new();
    for record in records {
        let goal = to_goal(record.clone(), today);
        let streak_info = streak::get_streak_info(conn, record.id, today)?;
        let (done, total, missed, future, percent, remaining) = goal_progress(record, today, index);
        let (minutes_read, minutes_this_week, progress_percent) = if record.category == "reading" {
            let week_from = week_start(today).format("%Y-%m-%d").to_string();
            let today_iso = today.format("%Y-%m-%d").to_string();
            let goal_start = parse_date(&record.start_date).unwrap_or(today);
            let minutes_from = goal_start.format("%Y-%m-%d").to_string();
            let minutes_read = reading_minutes(conn, record.id, &minutes_from, &today_iso)?;
            let minutes_this_week = reading_minutes(conn, record.id, &week_from, &today_iso)?;
            let progress_percent =
                reading_progress_percent(minutes_read, record.target_minutes_total, percent);
            (minutes_read, minutes_this_week, progress_percent)
        } else {
            (0, 0, percent)
        };

        summaries.push(GoalSummary {
            id: goal.id,
            title: goal.title,
            description: goal.description,
            start_date: goal.start_date,
            end_date: goal.end_date,
            status: goal.status,
            category: record.category.clone(),
            current_streak: streak_info.current,
            longest_streak: streak_info.longest,
            progress_percent,
            days_remaining: remaining,
            done_days: done,
            total_days: total,
            missed_days: missed,
            future_days: future,
            target_minutes_total: record.target_minutes_total,
            minutes_read,
            minutes_this_week,
        });
    }

    Ok(summaries)
}

fn build_aggregate_weekly(
    records: &[GoalRecord],
    year: i32,
    month: u32,
    today: NaiveDate,
    index: &LogIndex,
) -> Vec<WeekStat> {
    let (month_start, month_end) = month_bounds(year, month);
    let mut week_index = 1;
    let mut cursor = month_start;
    let mut stats = Vec::new();

    while cursor <= month_end {
        let week_end = (cursor + Duration::days(6)).min(month_end);
        let mut total = 0u32;
        let mut done = 0u32;
        let mut day = cursor;

        while day <= week_end {
            if day <= today {
                let date = day.format("%Y-%m-%d").to_string();
                for record in records {
                    let start = parse_date(&record.start_date).unwrap_or(day);
                    let end = parse_date(&record.end_date).unwrap_or(day);
                    if in_range(day, start, end) {
                        total += 1;
                        if log_is_done(index, record.id, &date) {
                            done += 1;
                        }
                    }
                }
            }
            day += Duration::days(1);
        }

        let percent = if total == 0 {
            0
        } else {
            ((done as f64 / total as f64) * 100.0).round() as u32
        };

        stats.push(WeekStat {
            week_label: format!("Tuần {week_index}"),
            done,
            total,
            percent,
        });

        week_index += 1;
        cursor = week_end + Duration::days(1);
    }

    stats
}

fn build_year_heatmap(today: NaiveDate, records: &[GoalRecord], index: &LogIndex) -> Vec<DayCell> {
    let year = today.year();
    let start = NaiveDate::from_ymd_opt(year, 1, 1).expect("valid");
    let mut cells = Vec::new();
    let mut day = start;

    while day <= today {
        let date = day.format("%Y-%m-%d").to_string();
        let mut done_count = 0u32;
        let mut active_count = 0u32;
        let mut any_done = false;
        let mut any_skipped = false;

        for record in records {
            let gs = parse_date(&record.start_date).unwrap_or(day);
            let ge = parse_date(&record.end_date).unwrap_or(day);
            if !in_range(day, gs, ge) {
                continue;
            }
            active_count += 1;
            match log_status(index, record.id, &date).as_deref() {
                Some("done") => {
                    any_done = true;
                    done_count += 1;
                }
                Some("skipped") => any_skipped = true,
                _ => {}
            }
        }

        let status = if any_done {
            Some("done".to_string())
        } else if any_skipped {
            Some("skipped".to_string())
        } else {
            None
        };

        cells.push(DayCell {
            date,
            status,
            done_count,
            active_count,
        });
        day += Duration::days(1);
    }

    cells
}

pub fn build_overview(
    conn: &Connection,
    today: NaiveDate,
    year: i32,
    month: u32,
) -> DbResult<OverviewReport> {
    let records: Vec<GoalRecord> = list(conn)?
        .into_iter()
        .filter(|r| r.category != "reading")
        .collect();
    let year_start = NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("valid year");
    let from = year_start.format("%Y-%m-%d").to_string();
    let to = today.format("%Y-%m-%d").to_string();
    let index = crate::db::daily_logs::load_index_for_range(conn, &from, &to)?;
    let summaries = summaries_from_records(conn, &records, today, &index)?;
    let total_goals = summaries.len() as u32;
    let active_goals = summaries.iter().filter(|g| g.status == "active").count() as u32;

    let mut overall_done = 0u32;
    let mut overall_total = 0u32;
    let mut today_done = 0u32;
    let mut today_total = 0u32;
    let mut best_current = 0u32;
    let mut best_longest = 0u32;
    let today_str = today.format("%Y-%m-%d").to_string();

    let goal_cards: Vec<GoalOverviewCard> = summaries
        .iter()
        .map(|g| {
            overall_done += g.done_days;
            overall_total += g.total_days;
            if g.status == "active" {
                today_total += 1;
                if log_is_done(&index, g.id, &today_str) {
                    today_done += 1;
                }
            }
            best_current = best_current.max(g.current_streak);
            best_longest = best_longest.max(g.longest_streak);
            GoalOverviewCard {
                goal_id: g.id,
                title: g.title.clone(),
                status: g.status.clone(),
                progress_percent: g.progress_percent,
                done_days: g.done_days,
                total_days: g.total_days,
                current_streak: g.current_streak,
            }
        })
        .collect();

    let overall_percent = if overall_total == 0 {
        0
    } else {
        ((overall_done as f64 / overall_total as f64) * 100.0).round() as u32
    };

    Ok(OverviewReport {
        total_goals,
        active_goals,
        overall_percent,
        overall_done_days: overall_done,
        overall_total_days: overall_total,
        today_done,
        today_total,
        best_streak: StreakInfo {
            current: best_current,
            longest: best_longest,
        },
        goal_cards,
        weekly_completion: build_aggregate_weekly(&records, year, month, today, &index),
        year_heatmap: build_year_heatmap(today, &records, &index),
    })
}

pub fn update_goal(conn: &Connection, id: i64, input: &UpdateGoalInput) -> DbResult<()> {
    goals::get_by_id(conn, id)?;
    goals::update(conn, id, input)
}

pub fn delete_goal(conn: &Connection, id: i64) -> DbResult<()> {
    goals::get_by_id(conn, id)?;
    goals::delete(conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::daily_logs::upsert;
    use crate::db::{open, schema};
    use crate::models::daily_log::UpsertDailyLogInput;
    use crate::models::goal::CreateGoalInput;

    fn insert_goal(conn: &Connection, start: &str, end: &str) -> i64 {
        goals::insert(
            conn,
            &CreateGoalInput {
                title: "Test".to_string(),
                description: None,
                start_date: start.to_string(),
                end_date: end.to_string(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap()
    }

    fn upsert_done(conn: &Connection, goal_id: i64, log_date: &str) {
        upsert(
            conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: log_date.to_string(),
                status: "done".to_string(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn progress_counts_only_logs_in_goal_range() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let goal_id = insert_goal(&conn, "2026-07-01", "2026-07-31");

        upsert_done(&conn, goal_id, "2026-06-28");
        upsert_done(&conn, goal_id, "2026-07-05");

        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let summaries = list_summaries(&conn, today).unwrap();
        assert_eq!(summaries[0].done_days, 1);
        assert_eq!(summaries[0].total_days, 31);
        assert_eq!(summaries[0].missed_days, 9);
        assert_eq!(summaries[0].future_days, 21);
        assert_eq!(summaries[0].progress_percent, 3);
    }

    #[test]
    fn progress_full_cycle_example_july_1_to_11() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let goal_id = insert_goal(&conn, "2026-07-01", "2026-07-11");
        upsert_done(&conn, goal_id, "2026-07-05");

        let today = NaiveDate::from_ymd_opt(2026, 7, 9).unwrap();
        let summaries = list_summaries(&conn, today).unwrap();
        assert_eq!(summaries[0].total_days, 11);
        assert_eq!(summaries[0].done_days, 1);
        assert_eq!(summaries[0].missed_days, 8);
        assert_eq!(summaries[0].future_days, 2);
        assert_eq!(summaries[0].progress_percent, 9);
    }

    #[test]
    fn progress_before_start_all_future() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        insert_goal(&conn, "2026-07-10", "2026-07-20");

        let today = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
        let summaries = list_summaries(&conn, today).unwrap();
        assert_eq!(summaries[0].total_days, 11);
        assert_eq!(summaries[0].done_days, 0);
        assert_eq!(summaries[0].missed_days, 0);
        assert_eq!(summaries[0].future_days, 11);
        assert_eq!(summaries[0].progress_percent, 0);
    }

    #[test]
    fn progress_after_end_no_future() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let goal_id = insert_goal(&conn, "2026-07-01", "2026-07-05");
        upsert_done(&conn, goal_id, "2026-07-02");
        upsert_done(&conn, goal_id, "2026-07-03");

        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let summaries = list_summaries(&conn, today).unwrap();
        assert_eq!(summaries[0].total_days, 5);
        assert_eq!(summaries[0].done_days, 2);
        assert_eq!(summaries[0].missed_days, 3);
        assert_eq!(summaries[0].future_days, 0);
        assert_eq!(summaries[0].progress_percent, 40);
    }
}
