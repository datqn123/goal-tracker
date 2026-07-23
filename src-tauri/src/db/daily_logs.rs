use chrono::Utc;
use rusqlite::{params, Connection};

use crate::db::goals;
use crate::db::reminders;
use crate::db::DbResult;
use crate::models::daily_log::{DailyLog, UpsertDailyLogInput};
use crate::models::goal::parse_date;

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DailyLog> {
    Ok(DailyLog {
        id: row.get(0)?,
        goal_id: row.get(1)?,
        log_date: row.get(2)?,
        status: row.get(3)?,
        note: row.get(4)?,
        duration_minutes: row.get(5)?,
    })
}

pub fn get_for_month(
    conn: &Connection,
    goal_id: i64,
    year: i32,
    month: u32,
) -> DbResult<Vec<DailyLog>> {
    let prefix = format!("{year:04}-{month:02}");
    let mut stmt = conn.prepare(
        "SELECT id, goal_id, log_date, status, note, duration_minutes
         FROM daily_logs
         WHERE goal_id = ?1 AND log_date LIKE ?2
         ORDER BY log_date ASC",
    )?;

    let pattern = format!("{prefix}%");
    let logs = stmt
        .query_map(params![goal_id, pattern], map_row)?
        .filter_map(|row| row.ok())
        .collect();

    Ok(logs)
}

pub fn upsert(conn: &Connection, input: &UpsertDailyLogInput) -> DbResult<DailyLog> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO daily_logs
         (goal_id, log_date, status, note, duration_minutes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, COALESCE(?5, 0), ?6, ?6)
         ON CONFLICT(goal_id, log_date) DO UPDATE SET
           status = excluded.status,
           note = excluded.note,
           duration_minutes = COALESCE(?5, daily_logs.duration_minutes),
           updated_at = excluded.updated_at",
        params![
            input.goal_id,
            input.log_date,
            input.status,
            input.note,
            input.duration_minutes,
            now,
        ],
    )?;

    let log = conn.query_row(
        "SELECT id, goal_id, log_date, status, note, duration_minutes
         FROM daily_logs WHERE goal_id = ?1 AND log_date = ?2",
        params![input.goal_id, input.log_date],
        map_row,
    )?;

    if log.status == "done" || log.status == "skipped" {
        reminders::suppress_goal_occurrence_for_day(conn, log.goal_id, &log.log_date)?;
    }

    Ok(log)
}

pub fn delete(conn: &Connection, goal_id: i64, log_date: &str) -> DbResult<()> {
    conn.execute(
        "DELETE FROM daily_logs WHERE goal_id = ?1 AND log_date = ?2",
        params![goal_id, log_date],
    )?;

    // Clearing the log may restore eligibility — only future dues are scheduled.
    if let Ok(goal) = goals::get_by_id(conn, goal_id) {
        if let Some(setting) = reminders::get_goal_reminder(conn, goal_id)? {
            if setting.enabled {
                if let Some(day) = parse_date(log_date) {
                    reminders::sync_goal_occurrence_for_day(
                        conn,
                        goal_id,
                        true,
                        &setting.reminder_time,
                        &goal.start_date,
                        &goal.end_date,
                        day,
                    )?;
                }
            }
        }
    }
    Ok(())
}

pub type LogIndex = std::collections::HashMap<(i64, String), String>;

pub fn load_index_for_range(
    conn: &Connection,
    from_date: &str,
    to_date: &str,
) -> DbResult<LogIndex> {
    let mut stmt = conn.prepare(
        "SELECT goal_id, log_date, status FROM daily_logs
         WHERE log_date >= ?1 AND log_date <= ?2",
    )?;
    let rows = stmt.query_map(params![from_date, to_date], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;

    let mut index = LogIndex::new();
    for row in rows {
        let (goal_id, log_date, status) = row?;
        index.insert((goal_id, log_date), status);
    }
    Ok(index)
}

pub fn get_for_range(
    conn: &Connection,
    goal_id: i64,
    from_date: &str,
    to_date: &str,
) -> DbResult<Vec<DailyLog>> {
    let mut stmt = conn.prepare(
        "SELECT id, goal_id, log_date, status, note, duration_minutes
         FROM daily_logs
         WHERE goal_id = ?1 AND log_date >= ?2 AND log_date <= ?3
         ORDER BY log_date ASC",
    )?;
    let logs = stmt
        .query_map(params![goal_id, from_date, to_date], map_row)?
        .filter_map(|row| row.ok())
        .collect();
    Ok(logs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{dates, goals, open, schema};
    use crate::models::daily_log::UpsertDailyLogInput;
    use crate::models::goal::CreateGoalInput;
    use chrono::Local;

    fn setup_goal(conn: &rusqlite::Connection) -> i64 {
        schema::init(conn).unwrap();
        goals::insert(
            conn,
            &CreateGoalInput {
                title: "Test".to_string(),
                description: None,
                start_date: "2026-07-01".to_string(),
                end_date: "2026-07-31".to_string(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn upsert_and_query_month_logs() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-05".to_string(),
                status: "done".to_string(),
                note: Some("OK".to_string()),
                duration_minutes: None,
            },
        )
        .unwrap();

        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].status, "done");
        assert_eq!(logs[0].note.as_deref(), Some("OK"));
    }

    #[test]
    fn upsert_updates_existing_log() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        let input = UpsertDailyLogInput {
            goal_id,
            log_date: "2026-07-10".to_string(),
            status: "done".to_string(),
            note: None,
            duration_minutes: None,
        };
        upsert(&conn, &input).unwrap();

        upsert(
            &conn,
            &UpsertDailyLogInput {
                status: "skipped".to_string(),
                note: Some("Nghỉ".to_string()),
                ..input
            },
        )
        .unwrap();

        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert_eq!(logs[0].status, "skipped");
    }

    #[test]
    fn upsert_without_duration_preserves_existing_minutes() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-05".to_string(),
                status: "done".to_string(),
                note: None,
                duration_minutes: Some(45),
            },
        )
        .unwrap();

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-05".to_string(),
                status: "done".to_string(),
                note: Some("Updated".to_string()),
                duration_minutes: None,
            },
        )
        .unwrap();

        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert_eq!(logs[0].duration_minutes, 45);
        assert_eq!(logs[0].note.as_deref(), Some("Updated"));
    }

    #[test]
    fn delete_removes_log() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-03".to_string(),
                status: "done".to_string(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();

        delete(&conn, goal_id, "2026-07-03").unwrap();
        let logs = get_for_month(&conn, goal_id, 2026, 7).unwrap();
        assert!(logs.is_empty());
    }

    #[test]
    fn upsert_done_or_skipped_suppresses_goal_day_occurrence() {
        use crate::db::reminder_schedule;
        use crate::db::reminders;
        use crate::models::reminder::{ReminderOccurrenceState, ReminderOwnerKind};
        use chrono::{NaiveDate, NaiveTime, TimeZone};

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        let goal_id = setup_goal(&conn);
        let day = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let due = Local
            .from_local_datetime(&day.and_time(NaiveTime::from_hms_opt(20, 0, 0).unwrap()))
            .single()
            .unwrap();
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            day,
            due,
        )
        .unwrap();
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-10".into(),
                status: "done".into(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();
        let after_done = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(after_done.state, ReminderOccurrenceState::Suppressed);

        // Reset to scheduled for skipped path.
        reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            day,
            due,
        )
        .unwrap();
        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-10".into(),
                status: "skipped".into(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();
        let after_skip = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(after_skip.state, ReminderOccurrenceState::Suppressed);

        let setting = reminders::get_goal_reminder(&conn, goal_id)
            .unwrap()
            .expect("setting unchanged");
        assert!(setting.enabled);
    }

    #[test]
    fn delete_log_does_not_revive_past_due_occurrence() {
        use crate::db::reminder_schedule;
        use crate::db::reminders;
        use crate::models::reminder::{ReminderOccurrenceState, ReminderOwnerKind};
        use chrono::{NaiveDate, NaiveTime, TimeZone};

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let goal_id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "G".into(),
                description: None,
                start_date: "2026-07-01".into(),
                end_date: "2026-07-31".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
            },
        )
        .unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let due = Local
            .from_local_datetime(&day.and_time(NaiveTime::from_hms_opt(9, 0, 0).unwrap()))
            .single()
            .unwrap();
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            day,
            due,
        )
        .unwrap();
        reminders::suppress_goal_occurrence_for_day(&conn, goal_id, "2026-07-10").unwrap();
        assert_eq!(
            reminders::get_occurrence(&conn, occ.id).unwrap().state,
            ReminderOccurrenceState::Suppressed
        );

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-10".into(),
                status: "done".into(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();

        // Wall clock is after 2026-07-10 09:00 (suite runs on 2026-07-18+), so clear
        // must not resurrect a past-due scheduled fire.
        delete(&conn, goal_id, "2026-07-10").unwrap();
        let after = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(after.state, ReminderOccurrenceState::Suppressed);
        assert!(reminders::list_due_occurrences(&conn, Local::now())
            .unwrap()
            .iter()
            .all(|o| o.id != occ.id));
    }

    #[test]
    fn delete_log_revives_future_occurrence() {
        use crate::db::reminder_schedule;
        use crate::db::reminders;
        use crate::models::reminder::{ReminderOccurrenceState, ReminderOwnerKind};
        use chrono::{Duration, NaiveTime};

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let day = dates::local_today() + Duration::days(1);
        let day_s = dates::iso(day);
        let goal_id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "Future".into(),
                description: None,
                start_date: day_s.clone(),
                end_date: day_s.clone(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
            },
        )
        .unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            day,
            due,
        )
        .unwrap();

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: day_s.clone(),
                status: "done".into(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();
        assert_eq!(
            reminders::get_occurrence(&conn, occ.id).unwrap().state,
            ReminderOccurrenceState::Suppressed
        );

        delete(&conn, goal_id, &day_s).unwrap();
        let revived = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(revived.state, ReminderOccurrenceState::Scheduled);
    }
}
