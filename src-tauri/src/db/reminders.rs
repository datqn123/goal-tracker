use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime};
use rusqlite::{params, Connection, OptionalExtension};

use crate::db::goals;
use crate::db::reminder_schedule;
use crate::db::{DbError, DbResult};
use crate::models::goal::parse_date;
use crate::models::reminder::{
    ReminderOccurrence, ReminderOccurrenceState, ReminderOwnerKind, ReminderSetting,
    DEFAULT_REMINDER_TIME,
};

#[derive(Debug, Clone)]
pub struct MissedGoal {
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct ReminderSettingRow {
    pub enabled: bool,
    pub reminder_time: String,
    pub created_at: String,
    pub updated_at: String,
}

fn parse_state(value: &str) -> DbResult<ReminderOccurrenceState> {
    match value {
        "scheduled" => Ok(ReminderOccurrenceState::Scheduled),
        "active" => Ok(ReminderOccurrenceState::Active),
        "snoozed" => Ok(ReminderOccurrenceState::Snoozed),
        "dismissed" => Ok(ReminderOccurrenceState::Dismissed),
        "suppressed" => Ok(ReminderOccurrenceState::Suppressed),
        other => Err(DbError::Logic(format!(
            "Trạng thái lần nhắc không hợp lệ: {other}"
        ))),
    }
}

fn map_occurrence_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReminderOccurrence> {
    let todo_id: Option<i64> = row.get(1)?;
    let goal_id: Option<i64> = row.get(2)?;
    let (owner_kind, owner_id) = match (todo_id, goal_id) {
        (Some(id), None) => (ReminderOwnerKind::Todo, id),
        (None, Some(id)) => (ReminderOwnerKind::Goal, id),
        _ => {
            return Err(rusqlite::Error::FromSqlConversionFailure(
                1,
                rusqlite::types::Type::Null,
                Box::new(DbError::Logic("Lần nhắc phải có đúng một owner".into())),
            ));
        }
    };
    let state_raw: String = row.get(5)?;
    let state = parse_state(&state_raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(ReminderOccurrence {
        id: row.get(0)?,
        owner_kind,
        owner_id,
        reminder_date: row.get(3)?,
        next_fire_at: row.get(4)?,
        state,
        snoozed_until: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

const OCCURRENCE_SELECT: &str = "id, todo_id, goal_id, reminder_date, next_fire_at, state,
     snoozed_until, created_at, updated_at";

pub fn get_occurrence(conn: &Connection, occurrence_id: i64) -> DbResult<ReminderOccurrence> {
    conn.query_row(
        &format!("SELECT {OCCURRENCE_SELECT} FROM reminder_occurrences WHERE id = ?1"),
        params![occurrence_id],
        map_occurrence_row,
    )
    .map_err(|err| match err {
        rusqlite::Error::QueryReturnedNoRows => DbError::Logic("Không tìm thấy lần nhắc".into()),
        other => other.into(),
    })
}

pub fn find_occurrence(
    conn: &Connection,
    owner_kind: ReminderOwnerKind,
    owner_id: i64,
    reminder_date: &str,
) -> DbResult<Option<ReminderOccurrence>> {
    let sql = match owner_kind {
        ReminderOwnerKind::Todo => format!(
            "SELECT {OCCURRENCE_SELECT} FROM reminder_occurrences
             WHERE todo_id = ?1 AND reminder_date = ?2"
        ),
        ReminderOwnerKind::Goal => format!(
            "SELECT {OCCURRENCE_SELECT} FROM reminder_occurrences
             WHERE goal_id = ?1 AND reminder_date = ?2"
        ),
    };
    conn.query_row(&sql, params![owner_id, reminder_date], map_occurrence_row)
        .optional()
        .map_err(Into::into)
}

fn now_rfc3339() -> String {
    Local::now().to_rfc3339()
}

pub fn get_todo_reminder(conn: &Connection, todo_id: i64) -> DbResult<Option<ReminderSettingRow>> {
    conn.query_row(
        "SELECT enabled, reminder_time, created_at, updated_at
         FROM todo_reminders WHERE todo_id = ?1",
        params![todo_id],
        |row| {
            Ok(ReminderSettingRow {
                enabled: row.get::<_, i64>(0)? == 1,
                reminder_time: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

pub fn get_goal_reminder(conn: &Connection, goal_id: i64) -> DbResult<Option<ReminderSettingRow>> {
    conn.query_row(
        "SELECT enabled, reminder_time, created_at, updated_at
         FROM goal_reminders WHERE goal_id = ?1",
        params![goal_id],
        |row| {
            Ok(ReminderSettingRow {
                enabled: row.get::<_, i64>(0)? == 1,
                reminder_time: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

/// Occurrences due for delivery: `scheduled`/`snoozed` with `next_fire_at <= now`.
pub fn list_due_occurrences(
    conn: &Connection,
    now: DateTime<Local>,
) -> DbResult<Vec<ReminderOccurrence>> {
    let now_s = now.to_rfc3339();
    let mut stmt = conn.prepare(&format!(
        "SELECT {OCCURRENCE_SELECT} FROM reminder_occurrences
         WHERE state IN ('scheduled', 'snoozed')
           AND next_fire_at <= ?1
         ORDER BY next_fire_at ASC, id ASC"
    ))?;
    let rows = stmt
        .query_map(params![now_s], map_occurrence_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Active alarm occurrences (shown in the alarm window; not dismissed).
pub fn list_active_occurrences(conn: &Connection) -> DbResult<Vec<ReminderOccurrence>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {OCCURRENCE_SELECT} FROM reminder_occurrences
         WHERE state = 'active'
         ORDER BY updated_at ASC, id ASC"
    ))?;
    let rows = stmt
        .query_map([], map_occurrence_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn setting_to_dto(
    owner_kind: ReminderOwnerKind,
    owner_id: i64,
    row: Option<ReminderSettingRow>,
) -> ReminderSetting {
    match row {
        Some(r) => ReminderSetting {
            owner_kind,
            owner_id,
            enabled: r.enabled,
            reminder_time: r.reminder_time,
            created_at: r.created_at,
            updated_at: r.updated_at,
        },
        None => ReminderSetting {
            owner_kind,
            owner_id,
            enabled: false,
            reminder_time: DEFAULT_REMINDER_TIME.to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        },
    }
}

pub fn upsert_todo_reminder(
    conn: &Connection,
    todo_id: i64,
    enabled: bool,
    reminder_time: &str,
) -> DbResult<()> {
    let now = now_rfc3339();
    let enabled_i = if enabled { 1 } else { 0 };
    conn.execute(
        "INSERT INTO todo_reminders (todo_id, enabled, reminder_time, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(todo_id) DO UPDATE SET
           enabled = excluded.enabled,
           reminder_time = excluded.reminder_time,
           updated_at = excluded.updated_at",
        params![todo_id, enabled_i, reminder_time, now],
    )?;
    Ok(())
}

pub fn upsert_goal_reminder(
    conn: &Connection,
    goal_id: i64,
    enabled: bool,
    reminder_time: &str,
) -> DbResult<()> {
    let now = now_rfc3339();
    let enabled_i = if enabled { 1 } else { 0 };
    conn.execute(
        "INSERT INTO goal_reminders (goal_id, enabled, reminder_time, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(goal_id) DO UPDATE SET
           enabled = excluded.enabled,
           reminder_time = excluded.reminder_time,
           updated_at = excluded.updated_at",
        params![goal_id, enabled_i, reminder_time, now],
    )?;
    Ok(())
}

fn parse_hhmm(time: &str) -> DbResult<NaiveTime> {
    NaiveTime::parse_from_str(time, "%H:%M")
        .map_err(|_| DbError::Logic("Giờ nhắc không hợp lệ".into()))
}

fn is_open_occurrence(state: ReminderOccurrenceState) -> bool {
    matches!(
        state,
        ReminderOccurrenceState::Scheduled
            | ReminderOccurrenceState::Active
            | ReminderOccurrenceState::Snoozed
    )
}

fn suppress_open_occurrence_for_day(
    conn: &Connection,
    owner_kind: ReminderOwnerKind,
    owner_id: i64,
    reminder_date: &str,
) -> DbResult<()> {
    if let Some(occ) = find_occurrence(conn, owner_kind, owner_id, reminder_date)? {
        if is_open_occurrence(occ.state) {
            reminder_schedule::mark_suppressed(conn, occ.id)?;
        }
    }
    Ok(())
}

/// Suppress open occurrences for a Todo (keep reminder setting).
pub fn suppress_open_todo_occurrences(conn: &Connection, todo_id: i64) -> DbResult<()> {
    let mut stmt = conn.prepare(
        "SELECT id FROM reminder_occurrences
         WHERE todo_id = ?1 AND state IN ('scheduled', 'active', 'snoozed')",
    )?;
    let ids: Vec<i64> = stmt
        .query_map(params![todo_id], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for id in ids {
        reminder_schedule::mark_suppressed(conn, id)?;
    }
    Ok(())
}

/// Suppress the Goal/day occurrence if still open (keep reminder setting).
pub fn suppress_goal_occurrence_for_day(
    conn: &Connection,
    goal_id: i64,
    reminder_date: &str,
) -> DbResult<()> {
    suppress_open_occurrence_for_day(conn, ReminderOwnerKind::Goal, goal_id, reminder_date)
}

/// Upsert or suppress a Todo occurrence for the given schedule date.
pub fn sync_todo_occurrence(
    conn: &Connection,
    todo_id: i64,
    enabled: bool,
    reminder_time: &str,
    schedule_date: Option<&str>,
) -> DbResult<()> {
    sync_todo_occurrence_at(
        conn,
        todo_id,
        enabled,
        reminder_time,
        schedule_date,
        Local::now(),
    )
}

/// Like [`sync_todo_occurrence`] with an explicit `now` (no retroactive schedule).
pub fn sync_todo_occurrence_at(
    conn: &Connection,
    todo_id: i64,
    enabled: bool,
    reminder_time: &str,
    schedule_date: Option<&str>,
    now: DateTime<Local>,
) -> DbResult<()> {
    let Some(date_s) = schedule_date.filter(|d| !d.trim().is_empty()) else {
        return Ok(());
    };
    if !enabled {
        return suppress_open_occurrence_for_day(conn, ReminderOwnerKind::Todo, todo_id, date_s);
    }
    let date =
        parse_date(date_s).ok_or_else(|| DbError::Logic("Ngày xếp lịch không hợp lệ".into()))?;
    let time = parse_hhmm(reminder_time)?;
    let due = reminder_schedule::todo_due_at(date, time);

    if let Some(existing) = find_occurrence(conn, ReminderOwnerKind::Todo, todo_id, date_s)? {
        if existing.state == ReminderOccurrenceState::Dismissed {
            return Ok(());
        }
        // Past due: never create catch-up, but do not kill open rows — runtime delivers
        // within grace or suppresses as missed (§7.3).
        if due <= now {
            return Ok(());
        }
    } else if due <= now {
        // No row yet and time already passed — do not insert a catch-up occurrence.
        return Ok(());
    }

    reminder_schedule::upsert_scheduled_occurrence(
        conn,
        ReminderOwnerKind::Todo,
        todo_id,
        date,
        due,
    )?;
    Ok(())
}

/// Upsert today's Goal occurrence when enabled and `day` is in range.
pub fn sync_goal_occurrence_for_day(
    conn: &Connection,
    goal_id: i64,
    enabled: bool,
    reminder_time: &str,
    start_date: &str,
    end_date: &str,
    day: NaiveDate,
) -> DbResult<()> {
    sync_goal_occurrence_for_day_at(
        conn,
        goal_id,
        enabled,
        reminder_time,
        start_date,
        end_date,
        day,
        Local::now(),
    )
}

/// Like [`sync_goal_occurrence_for_day`] with an explicit `now` (no retroactive schedule).
pub fn sync_goal_occurrence_for_day_at(
    conn: &Connection,
    goal_id: i64,
    enabled: bool,
    reminder_time: &str,
    start_date: &str,
    end_date: &str,
    day: NaiveDate,
    now: DateTime<Local>,
) -> DbResult<()> {
    let day_s = day.format("%Y-%m-%d").to_string();
    if !enabled {
        return suppress_goal_occurrence_for_day(conn, goal_id, &day_s);
    }
    let start =
        parse_date(start_date).ok_or_else(|| DbError::Logic("Ngày bắt đầu không hợp lệ".into()))?;
    let end =
        parse_date(end_date).ok_or_else(|| DbError::Logic("Ngày kết thúc không hợp lệ".into()))?;

    let log_status: Option<String> = conn
        .query_row(
            "SELECT status FROM daily_logs WHERE goal_id = ?1 AND log_date = ?2",
            params![goal_id, day_s],
            |row| row.get(0),
        )
        .optional()?;
    if !reminder_schedule::eligible_goal(start, end, day, log_status.as_deref()) {
        return suppress_goal_occurrence_for_day(conn, goal_id, &day_s);
    }

    let time = parse_hhmm(reminder_time)?;
    let Some(due) = reminder_schedule::goal_due_at(start, end, day, time) else {
        return Ok(());
    };

    if let Some(existing) = find_occurrence(conn, ReminderOwnerKind::Goal, goal_id, &day_s)? {
        if existing.state == ReminderOccurrenceState::Dismissed {
            return Ok(());
        }
        // Past due: leave scheduled/snoozed/active for the runtime. Suppressing here
        // would prevent on-time delivery (ensure_today runs every tick before list_due).
        if due <= now {
            return Ok(());
        }
    } else if due <= now {
        // Overnight ensure must not invent a catch-up fire after the clock passed.
        return Ok(());
    }

    reminder_schedule::upsert_scheduled_occurrence(
        conn,
        ReminderOwnerKind::Goal,
        goal_id,
        day,
        due,
    )?;
    Ok(())
}

/// Ensure each enabled Goal has a scheduled occurrence for `today` when still eligible/future.
pub fn ensure_today_goal_occurrences(
    conn: &Connection,
    today: NaiveDate,
    now: DateTime<Local>,
) -> DbResult<()> {
    let records = goals::list(conn)?;
    for r in records {
        let Some(setting) = get_goal_reminder(conn, r.id)? else {
            continue;
        };
        if !setting.enabled {
            continue;
        }
        sync_goal_occurrence_for_day_at(
            conn,
            r.id,
            true,
            &setting.reminder_time,
            &r.start_date,
            &r.end_date,
            today,
            now,
        )?;
    }
    Ok(())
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
            out.push(MissedGoal { title: r.title });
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

#[allow(dead_code)]
pub fn default_reminder_time() -> &'static str {
    DEFAULT_REMINDER_TIME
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
                reminder_enabled: None,
                reminder_time: None,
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
                title: "JLPT".into()
            }]),
            "Hôm qua bạn chưa hoàn thành: JLPT"
        );
        assert_eq!(
            toast_body(&[
                MissedGoal { title: "A".into() },
                MissedGoal { title: "B".into() }
            ]),
            "Hôm qua còn 2 mục tiêu chưa hoàn thành"
        );
    }

    #[test]
    fn get_and_find_occurrence_roundtrip() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let ts = "2026-07-18T09:00:00+07:00";
        conn.execute(
            "INSERT INTO todos (id, title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
             VALUES (1, 'T', NULL, 'todo', 'medium', 0, ?1, NULL, ?1)",
            [ts],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO reminder_occurrences
             (todo_id, goal_id, reminder_date, next_fire_at, state, snoozed_until, created_at, updated_at)
             VALUES (1, NULL, '2026-07-18', ?1, 'scheduled', NULL, ?1, ?1)",
            [ts],
        )
        .unwrap();

        let found = find_occurrence(&conn, ReminderOwnerKind::Todo, 1, "2026-07-18")
            .unwrap()
            .expect("occurrence");
        assert_eq!(found.owner_kind, ReminderOwnerKind::Todo);
        assert_eq!(found.owner_id, 1);
        assert_eq!(found.state, ReminderOccurrenceState::Scheduled);

        let by_id = get_occurrence(&conn, found.id).unwrap();
        assert_eq!(by_id.id, found.id);
        assert!(get_occurrence(&conn, 999).is_err());
        assert!(
            find_occurrence(&conn, ReminderOwnerKind::Todo, 1, "2099-01-01")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn sync_todo_skips_past_due_and_leaves_suppressed() {
        use chrono::{NaiveDate, NaiveTime, TimeZone};

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let ts = "2026-07-18T08:00:00+07:00";
        conn.execute(
            "INSERT INTO todos (id, title, notes, status, priority, board_sort_order, created_at, completed_at, updated_at)
             VALUES (1, 'T', NULL, 'todo', 'medium', 0, ?1, NULL, ?1)",
            [ts],
        )
        .unwrap();
        upsert_todo_reminder(&conn, 1, true, "09:00").unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            1,
            day,
            due,
        )
        .unwrap();
        suppress_open_todo_occurrences(&conn, 1).unwrap();

        let afternoon = Local
            .with_ymd_and_hms(2026, 7, 18, 15, 0, 0)
            .single()
            .unwrap();
        sync_todo_occurrence_at(&conn, 1, true, "09:00", Some("2026-07-18"), afternoon).unwrap();
        assert_eq!(
            get_occurrence(&conn, occ.id).unwrap().state,
            ReminderOccurrenceState::Suppressed
        );
    }

    #[test]
    fn sync_goal_past_due_leaves_existing_scheduled() {
        use chrono::{NaiveDate, TimeZone};

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert_goal(&conn, "G", "2026-07-01", "2026-07-31");
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let morning = Local
            .with_ymd_and_hms(2026, 7, 18, 8, 0, 0)
            .single()
            .unwrap();
        sync_goal_occurrence_for_day_at(
            &conn,
            id,
            true,
            "09:00",
            "2026-07-01",
            "2026-07-31",
            day,
            morning,
        )
        .unwrap();
        let occ = find_occurrence(&conn, ReminderOwnerKind::Goal, id, "2026-07-18")
            .unwrap()
            .expect("scheduled");
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);

        let after_due = Local
            .with_ymd_and_hms(2026, 7, 18, 9, 1, 0)
            .single()
            .unwrap();
        sync_goal_occurrence_for_day_at(
            &conn,
            id,
            true,
            "09:00",
            "2026-07-01",
            "2026-07-31",
            day,
            after_due,
        )
        .unwrap();
        assert_eq!(
            get_occurrence(&conn, occ.id).unwrap().state,
            ReminderOccurrenceState::Scheduled,
            "ensure/sync must not suppress a due scheduled row before the runtime claims it"
        );
    }

    #[test]
    fn sync_goal_suppresses_when_daily_log_done() {
        use chrono::{NaiveDate, TimeZone};

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert_goal(&conn, "G", "2026-07-01", "2026-07-31");
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let morning = Local
            .with_ymd_and_hms(2026, 7, 18, 8, 0, 0)
            .single()
            .unwrap();
        sync_goal_occurrence_for_day_at(
            &conn,
            id,
            true,
            "20:00",
            "2026-07-01",
            "2026-07-31",
            day,
            morning,
        )
        .unwrap();
        let occ = find_occurrence(&conn, ReminderOwnerKind::Goal, id, "2026-07-18")
            .unwrap()
            .expect("scheduled");
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);

        upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id: id,
                log_date: "2026-07-18".into(),
                status: "done".into(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();
        // upsert already suppresses; sync should keep suppressed
        sync_goal_occurrence_for_day_at(
            &conn,
            id,
            true,
            "20:00",
            "2026-07-01",
            "2026-07-31",
            day,
            morning,
        )
        .unwrap();
        assert_eq!(
            get_occurrence(&conn, occ.id).unwrap().state,
            ReminderOccurrenceState::Suppressed
        );
    }

    #[test]
    fn ensure_today_schedules_future_goal_occurrence() {
        use chrono::{Duration, TimeZone};

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "Overnight".into(),
                description: None,
                start_date: "2026-07-01".into(),
                end_date: "2026-07-31".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("20:00".into()),
            },
        )
        .unwrap();
        // Simulate no row for today yet (overnight gap).
        conn.execute(
            "DELETE FROM reminder_occurrences WHERE goal_id = ?1",
            params![id],
        )
        .unwrap();

        let morning = Local
            .with_ymd_and_hms(2026, 7, 18, 8, 0, 0)
            .single()
            .unwrap();
        ensure_today_goal_occurrences(&conn, today, morning).unwrap();
        let occ = find_occurrence(&conn, ReminderOwnerKind::Goal, id, "2026-07-18")
            .unwrap()
            .expect("today occurrence");
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);

        // After due time, ensure must not create a retroactive fire.
        let evening = morning + Duration::hours(13);
        conn.execute(
            "DELETE FROM reminder_occurrences WHERE goal_id = ?1",
            params![id],
        )
        .unwrap();
        ensure_today_goal_occurrences(&conn, today, evening).unwrap();
        assert!(
            find_occurrence(&conn, ReminderOwnerKind::Goal, id, "2026-07-18")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn delete_goal_cascades_reminder_rows() {
        use chrono::NaiveTime;

        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert_goal(&conn, "G", "2026-07-01", "2026-07-31");
        let day = NaiveDate::from_ymd_opt(2026, 7, 20).unwrap();
        let due = reminder_schedule::goal_due_at(
            NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 31).unwrap(),
            day,
            NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        )
        .unwrap();
        reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            id,
            day,
            due,
        )
        .unwrap();

        goals::delete(&conn, id).unwrap();
        assert!(get_goal_reminder(&conn, id).unwrap().is_none());
        let occ_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM reminder_occurrences WHERE goal_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(occ_count, 0);
    }
}
