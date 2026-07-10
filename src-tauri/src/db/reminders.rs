use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};

use crate::db::goals;
use crate::db::DbResult;
use crate::models::goal::parse_date;

#[derive(Debug, Clone)]
pub struct MissedGoal {
    pub id: i64,
    pub title: String,
}

pub fn list_missed_yesterday(conn: &Connection, today: NaiveDate) -> DbResult<Vec<MissedGoal>> {
    let yesterday = today - Duration::days(1);
    let y = yesterday.format("%Y-%m-%d").to_string();
    let records = goals::list(conn)?;
    let mut out = Vec::new();

    for r in records {
        let start = parse_date(&r.start_date).unwrap_or(yesterday);
        let end = parse_date(&r.end_date).unwrap_or(yesterday);
        if yesterday < start || yesterday > end {
            continue;
        }

        let done = conn
            .query_row(
                "SELECT 1 FROM daily_logs
                 WHERE goal_id = ?1 AND log_date = ?2 AND status = 'done'",
                params![r.id, y],
                |_| Ok(true),
            )
            .optional()?
            .unwrap_or(false);

        if !done {
            out.push(MissedGoal {
                id: r.id,
                title: r.title,
            });
        }
    }

    Ok(out)
}

pub fn toast_body(missed: &[MissedGoal]) -> String {
    match missed.len() {
        0 => String::new(),
        1 => format!("Hôm qua bạn chưa hoàn thành: {}", missed[0].title),
        n => format!("Hôm qua còn {n} mục tiêu chưa hoàn thành"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::daily_logs::upsert;
    use crate::db::{open, schema};
    use crate::models::daily_log::UpsertDailyLogInput;
    use crate::models::goal::CreateGoalInput;

    fn insert_goal(conn: &Connection, title: &str, start: &str, end: &str) -> i64 {
        goals::insert(
            conn,
            &CreateGoalInput {
                title: title.to_string(),
                description: None,
                start_date: start.to_string(),
                end_date: end.to_string(),
                category: None,
                target_minutes_total: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn missed_when_no_log_yesterday() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        insert_goal(&conn, "G", "2026-07-01", "2026-07-31");
        let missed = list_missed_yesterday(&conn, today).unwrap();
        assert_eq!(missed.len(), 1);
        assert_eq!(missed[0].title, "G");
    }

    #[test]
    fn not_missed_when_done_yesterday() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let id = insert_goal(&conn, "G", "2026-07-01", "2026-07-31");
        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id: id,
                log_date: "2026-07-09".to_string(),
                status: "done".to_string(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();
        let missed = list_missed_yesterday(&conn, today).unwrap();
        assert!(missed.is_empty());
    }

    #[test]
    fn skipped_yesterday_still_missed() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let id = insert_goal(&conn, "G", "2026-07-01", "2026-07-31");
        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id: id,
                log_date: "2026-07-09".to_string(),
                status: "skipped".to_string(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();
        let missed = list_missed_yesterday(&conn, today).unwrap();
        assert_eq!(missed.len(), 1);
    }

    #[test]
    fn outside_range_not_considered() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        insert_goal(&conn, "Future", "2026-07-15", "2026-07-31");
        insert_goal(&conn, "Past", "2026-06-01", "2026-07-01");
        let missed = list_missed_yesterday(&conn, today).unwrap();
        assert!(missed.is_empty());
    }

    #[test]
    fn toast_body_formats() {
        assert_eq!(toast_body(&[]), "");
        assert_eq!(
            toast_body(&[MissedGoal {
                id: 1,
                title: "JLPT".into()
            }]),
            "Hôm qua bạn chưa hoàn thành: JLPT"
        );
        assert_eq!(
            toast_body(&[
                MissedGoal {
                    id: 1,
                    title: "A".into()
                },
                MissedGoal {
                    id: 2,
                    title: "B".into()
                }
            ]),
            "Hôm qua còn 2 mục tiêu chưa hoàn thành"
        );
    }
}
