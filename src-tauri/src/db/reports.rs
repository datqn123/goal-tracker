use std::collections::HashMap;

use chrono::{Duration, NaiveDate};

use rusqlite::Connection;

use crate::db::daily_logs::get_for_month;
use crate::db::dates::{in_range, month_bounds};
use crate::db::goals::get_by_id;
use crate::db::streak;
use crate::db::DbResult;
use crate::models::goal::parse_date;
use crate::models::report::{DayCell, GoalReport, StreakInfo, WeekStat};

fn build_weekly_stats(
    year: i32,
    month: u32,
    goal_start: NaiveDate,
    goal_end: NaiveDate,
    log_map: &HashMap<String, String>,
) -> Vec<WeekStat> {
    let (month_start, month_end) = month_bounds(year, month);
    let mut stats = Vec::new();
    let mut week_index = 1;
    let mut cursor = month_start;

    while cursor <= month_end {
        let week_end = (cursor + Duration::days(6)).min(month_end);
        let mut total = 0u32;
        let mut done = 0u32;
        let mut day = cursor;

        while day <= week_end {
            if in_range(day, goal_start, goal_end) {
                total += 1;
                let key = day.format("%Y-%m-%d").to_string();
                if log_map.get(&key).map(|s| s.as_str()) == Some("done") {
                    done += 1;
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

fn build_heatmap(
    year: i32,
    month: u32,
    goal_start: NaiveDate,
    goal_end: NaiveDate,
    log_map: &HashMap<String, String>,
) -> Vec<DayCell> {
    let (month_start, month_end) = month_bounds(year, month);
    let mut cells = Vec::new();
    let mut day = month_start;

    while day <= month_end {
        let date = day.format("%Y-%m-%d").to_string();
        let in_goal = in_range(day, goal_start, goal_end);
        let status = if in_goal {
            log_map.get(&date).cloned()
        } else {
            None
        };
        cells.push(DayCell {
            date,
            status: status.clone(),
            done_count: if status.as_deref() == Some("done") {
                1
            } else {
                0
            },
            active_count: if in_goal { 1 } else { 0 },
        });
        day += Duration::days(1);
    }

    cells
}

pub fn build_report(
    conn: &Connection,
    goal_id: i64,
    year: i32,
    month: u32,
    today: NaiveDate,
) -> DbResult<GoalReport> {
    let goal = get_by_id(conn, goal_id)?;
    let goal_start = parse_date(&goal.start_date).unwrap_or(today);
    let goal_end = parse_date(&goal.end_date).unwrap_or(today);

    let logs = get_for_month(conn, goal_id, year, month)?;
    let log_map: HashMap<String, String> = logs
        .into_iter()
        .map(|log| (log.log_date, log.status))
        .collect();

    let streak_raw = streak::get_streak_info(conn, goal_id, today)?;
    let streak = StreakInfo {
        current: streak_raw.current,
        longest: streak_raw.longest,
    };

    Ok(GoalReport {
        streak,
        weekly_completion: build_weekly_stats(year, month, goal_start, goal_end, &log_map),
        month_heatmap: build_heatmap(year, month, goal_start, goal_end, &log_map),
    })
}
