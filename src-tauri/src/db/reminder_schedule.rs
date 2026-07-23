use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, TimeZone};
use rusqlite::{params, Connection};

use crate::db::dates;
use crate::db::reminders;
use crate::db::{DbError, DbResult};
use crate::models::reminder::{ReminderOccurrence, ReminderOccurrenceState, ReminderOwnerKind};

/// Local due datetime for a Todo on its schedule date.
pub fn todo_due_at(schedule_date: NaiveDate, reminder_time: NaiveTime) -> DateTime<Local> {
    local_from_date_time(schedule_date, reminder_time)
}

/// Local due datetime for a Goal day, or `None` when `day` is outside `[start, end]` inclusive.
pub fn goal_due_at(
    goal_start: NaiveDate,
    goal_end: NaiveDate,
    day: NaiveDate,
    reminder_time: NaiveTime,
) -> Option<DateTime<Local>> {
    if !dates::in_range(day, goal_start, goal_end) {
        return None;
    }
    Some(local_from_date_time(day, reminder_time))
}

/// Next snooze fire time: exactly five minutes after `now`.
pub fn snooze_until(now: DateTime<Local>) -> DateTime<Local> {
    now + Duration::minutes(5)
}

/// Whether a Todo reminder occurrence may still fire.
///
/// Requires an open status, a schedule date matching the occurrence day, and
/// that the local calendar day of `now` has reached `reminder_date`.
pub fn eligible_todo(
    status: &str,
    schedule_date: Option<NaiveDate>,
    reminder_date: NaiveDate,
    now: DateTime<Local>,
) -> bool {
    if status != "todo" && status != "in_progress" {
        return false;
    }
    let Some(sched) = schedule_date else {
        return false;
    };
    if sched != reminder_date {
        return false;
    }
    now.date_naive() >= reminder_date
}

/// Whether a Goal reminder for `day` may still fire.
///
/// `done` and `skipped` daily logs are ineligible; missing or other statuses remain eligible
/// when `day` is inside `[start_date, end_date]` inclusive.
pub fn eligible_goal(
    start_date: NaiveDate,
    end_date: NaiveDate,
    day: NaiveDate,
    daily_log_status: Option<&str>,
) -> bool {
    if !dates::in_range(day, start_date, end_date) {
        return false;
    }
    match daily_log_status {
        Some("done") | Some("skipped") => false,
        _ => true,
    }
}

fn local_from_date_time(date: NaiveDate, time: NaiveTime) -> DateTime<Local> {
    let naive = date.and_time(time);
    match Local.from_local_datetime(&naive) {
        chrono::LocalResult::Single(dt) => dt,
        chrono::LocalResult::Ambiguous(earliest, _) => earliest,
        chrono::LocalResult::None => {
            // DST spring-forward gap: step one hour forward into a valid local time.
            let adjusted = naive + Duration::hours(1);
            Local
                .from_local_datetime(&adjusted)
                .single()
                .expect("local datetime after DST gap adjust")
        }
    }
}

fn now_rfc3339() -> String {
    Local::now().to_rfc3339()
}

fn format_local(dt: DateTime<Local>) -> String {
    dt.to_rfc3339()
}

fn owner_columns(owner_kind: ReminderOwnerKind, owner_id: i64) -> (Option<i64>, Option<i64>) {
    match owner_kind {
        ReminderOwnerKind::Todo => (Some(owner_id), None),
        ReminderOwnerKind::Goal => (None, Some(owner_id)),
    }
}

/// Insert or refresh one `scheduled` occurrence for the owner/day pair.
///
/// Does not create a second row for snooze; callers update the same row via [`set_snoozed_until`].
pub fn upsert_scheduled_occurrence(
    conn: &Connection,
    owner_kind: ReminderOwnerKind,
    owner_id: i64,
    reminder_date: NaiveDate,
    next_fire_at: DateTime<Local>,
) -> DbResult<ReminderOccurrence> {
    let date_iso = dates::iso(reminder_date);
    let fire = format_local(next_fire_at);
    let now = now_rfc3339();
    let (todo_id, goal_id) = owner_columns(owner_kind, owner_id);

    if let Some(existing) = reminders::find_occurrence(conn, owner_kind, owner_id, &date_iso)? {
        conn.execute(
            "UPDATE reminder_occurrences
             SET next_fire_at = ?1, state = 'scheduled', snoozed_until = NULL, updated_at = ?2
             WHERE id = ?3",
            params![fire, now, existing.id],
        )?;
        return reminders::get_occurrence(conn, existing.id);
    }

    conn.execute(
        "INSERT INTO reminder_occurrences
         (todo_id, goal_id, reminder_date, next_fire_at, state, snoozed_until, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'scheduled', NULL, ?5, ?5)",
        params![todo_id, goal_id, date_iso, fire, now],
    )?;
    let id = conn.last_insert_rowid();
    reminders::get_occurrence(conn, id)
}

/// Claim a due occurrence for delivery: `scheduled`/`snoozed` → `active`.
///
/// Idempotent while `active` or while `snoozed` before `snoozed_until`: second claim fails.
pub fn claim_due_occurrence(
    conn: &Connection,
    occurrence_id: i64,
    now: DateTime<Local>,
) -> DbResult<ReminderOccurrence> {
    let occ = reminders::get_occurrence(conn, occurrence_id)?;
    let now_s = format_local(now);

    match occ.state {
        ReminderOccurrenceState::Active => {
            return Err(DbError::Logic(
                "Lần nhắc đang hoạt động không thể claim lại".into(),
            ));
        }
        ReminderOccurrenceState::Dismissed | ReminderOccurrenceState::Suppressed => {
            return Err(DbError::Logic(
                "Lần nhắc đã kết thúc không thể claim".into(),
            ));
        }
        ReminderOccurrenceState::Scheduled => {
            let due = parse_local(&occ.next_fire_at)?;
            if now < due {
                return Err(DbError::Logic("Lần nhắc chưa đến giờ phát".into()));
            }
        }
        ReminderOccurrenceState::Snoozed => {
            let Some(until_s) = occ.snoozed_until.as_deref() else {
                return Err(DbError::Logic("Lần nhắc snooze thiếu thời điểm".into()));
            };
            let until = parse_local(until_s)?;
            if now < until {
                return Err(DbError::Logic(
                    "Lần nhắc đang snooze chưa đến giờ phát lại".into(),
                ));
            }
        }
    }

    conn.execute(
        "UPDATE reminder_occurrences
         SET state = 'active', snoozed_until = NULL, updated_at = ?1
         WHERE id = ?2",
        params![now_s, occurrence_id],
    )?;
    reminders::get_occurrence(conn, occurrence_id)
}

pub fn mark_active(conn: &Connection, occurrence_id: i64) -> DbResult<ReminderOccurrence> {
    set_state(conn, occurrence_id, ReminderOccurrenceState::Active, None)
}

pub fn mark_dismissed(conn: &Connection, occurrence_id: i64) -> DbResult<ReminderOccurrence> {
    set_state(
        conn,
        occurrence_id,
        ReminderOccurrenceState::Dismissed,
        None,
    )
}

pub fn mark_suppressed(conn: &Connection, occurrence_id: i64) -> DbResult<ReminderOccurrence> {
    set_state(
        conn,
        occurrence_id,
        ReminderOccurrenceState::Suppressed,
        None,
    )
}

/// Snooze updates the same occurrence: state `snoozed`, `snoozed_until` and `next_fire_at`.
pub fn set_snoozed_until(
    conn: &Connection,
    occurrence_id: i64,
    until: DateTime<Local>,
) -> DbResult<ReminderOccurrence> {
    let until_s = format_local(until);
    let now = now_rfc3339();
    let updated = conn.execute(
        "UPDATE reminder_occurrences
         SET state = 'snoozed', snoozed_until = ?1, next_fire_at = ?1, updated_at = ?2
         WHERE id = ?3",
        params![until_s, now, occurrence_id],
    )?;
    if updated == 0 {
        return Err(DbError::Logic("Không tìm thấy lần nhắc".into()));
    }
    reminders::get_occurrence(conn, occurrence_id)
}

fn set_state(
    conn: &Connection,
    occurrence_id: i64,
    state: ReminderOccurrenceState,
    snoozed_until: Option<&str>,
) -> DbResult<ReminderOccurrence> {
    let now = now_rfc3339();
    let state_s = state_as_str(state);
    let updated = conn.execute(
        "UPDATE reminder_occurrences
         SET state = ?1, snoozed_until = ?2, updated_at = ?3
         WHERE id = ?4",
        params![state_s, snoozed_until, now, occurrence_id],
    )?;
    if updated == 0 {
        return Err(DbError::Logic("Không tìm thấy lần nhắc".into()));
    }
    reminders::get_occurrence(conn, occurrence_id)
}

fn state_as_str(state: ReminderOccurrenceState) -> &'static str {
    match state {
        ReminderOccurrenceState::Scheduled => "scheduled",
        ReminderOccurrenceState::Active => "active",
        ReminderOccurrenceState::Snoozed => "snoozed",
        ReminderOccurrenceState::Dismissed => "dismissed",
        ReminderOccurrenceState::Suppressed => "suppressed",
    }
}

fn parse_local(value: &str) -> DbResult<DateTime<Local>> {
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Local))
        .map_err(|_| DbError::Logic(format!("Thời điểm không hợp lệ: {value}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::goals;
    use crate::db::todos;
    use crate::db::{open, schema};
    use crate::models::goal::CreateGoalInput;
    use crate::models::todo::CreateTodoInput;
    use std::path::Path;

    fn fixed_local(date: NaiveDate, hour: u32, min: u32) -> DateTime<Local> {
        let t = NaiveTime::from_hms_opt(hour, min, 0).unwrap();
        local_from_date_time(date, t)
    }

    fn insert_todo(conn: &Connection) -> i64 {
        todos::insert(
            conn,
            &CreateTodoInput {
                title: "T".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap()
    }

    fn insert_goal(conn: &Connection, start: &str, end: &str) -> i64 {
        goals::insert(
            conn,
            &CreateGoalInput {
                title: "G".into(),
                description: None,
                start_date: start.into(),
                end_date: end.into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn todo_due_at_combines_date_and_time() {
        let d = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let t = NaiveTime::from_hms_opt(9, 30, 0).unwrap();
        let due = todo_due_at(d, t);
        assert_eq!(due.date_naive(), d);
        assert_eq!(due.time(), t);
    }

    #[test]
    fn goal_due_at_respects_inclusive_bounds() {
        let start = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 7, 12).unwrap();
        let t = NaiveTime::from_hms_opt(20, 0, 0).unwrap();

        assert!(goal_due_at(start, end, start, t).is_some());
        assert!(goal_due_at(start, end, end, t).is_some());
        assert!(goal_due_at(start, end, start - Duration::days(1), t).is_none());
        assert!(goal_due_at(start, end, end + Duration::days(1), t).is_none());
    }

    #[test]
    fn snooze_until_is_exactly_five_minutes() {
        let now = fixed_local(NaiveDate::from_ymd_opt(2026, 7, 18).unwrap(), 9, 0);
        assert_eq!(snooze_until(now), now + Duration::minutes(5));
    }

    #[test]
    fn eligible_todo_one_shot_rules() {
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let on_day = fixed_local(day, 10, 0);
        let before_day = fixed_local(day - Duration::days(1), 10, 0);

        assert!(eligible_todo("todo", Some(day), day, on_day));
        assert!(eligible_todo("in_progress", Some(day), day, on_day));
        assert!(!eligible_todo("done", Some(day), day, on_day));
        assert!(!eligible_todo("cancelled", Some(day), day, on_day));
        assert!(!eligible_todo("todo", None, day, on_day));
        assert!(!eligible_todo(
            "todo",
            Some(day + Duration::days(1)),
            day,
            on_day
        ));
        assert!(!eligible_todo("todo", Some(day), day, before_day));
    }

    #[test]
    fn eligible_goal_start_end_and_log_status() {
        let start = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 7, 12).unwrap();

        assert!(eligible_goal(start, end, start, None));
        assert!(eligible_goal(start, end, end, Some("pending")));
        assert!(!eligible_goal(start, end, start - Duration::days(1), None));
        assert!(!eligible_goal(start, end, end + Duration::days(1), None));
        assert!(!eligible_goal(start, end, start, Some("done")));
        assert!(!eligible_goal(start, end, start, Some("skipped")));
    }

    #[test]
    fn todo_occurrence_upsert_is_one_shot_per_day() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let todo_id = insert_todo(&conn);
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());

        let a =
            upsert_scheduled_occurrence(&conn, ReminderOwnerKind::Todo, todo_id, day, due).unwrap();
        let b = upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            todo_id,
            day,
            due + Duration::hours(1),
        )
        .unwrap();

        assert_eq!(a.id, b.id);
        assert_eq!(b.state, ReminderOccurrenceState::Scheduled);
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM reminder_occurrences WHERE todo_id = ?1",
                params![todo_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn goal_occurrence_one_per_day() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let goal_id = insert_goal(&conn, "2026-07-10", "2026-07-12");
        let d1 = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 7, 11).unwrap();
        let t = NaiveTime::from_hms_opt(20, 0, 0).unwrap();

        upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            d1,
            goal_due_at(d1, d1, d1, t).unwrap(),
        )
        .unwrap();
        upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            d2,
            goal_due_at(d1, d2, d2, t).unwrap(),
        )
        .unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM reminder_occurrences WHERE goal_id = ?1",
                params![goal_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn unscheduled_todo_suppression() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let todo_id = insert_todo(&conn);
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ =
            upsert_scheduled_occurrence(&conn, ReminderOwnerKind::Todo, todo_id, day, due).unwrap();

        assert!(!eligible_todo("todo", None, day, due));
        let suppressed = mark_suppressed(&conn, occ.id).unwrap();
        assert_eq!(suppressed.state, ReminderOccurrenceState::Suppressed);
        assert!(claim_due_occurrence(&conn, occ.id, due + Duration::hours(1)).is_err());
    }

    #[test]
    fn done_and_skipped_goal_suppression() {
        let start = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 7, 12).unwrap();
        assert!(!eligible_goal(start, end, start, Some("done")));
        assert!(!eligible_goal(start, end, start, Some("skipped")));

        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let goal_id = insert_goal(&conn, "2026-07-10", "2026-07-12");
        let due = goal_due_at(
            start,
            end,
            start,
            NaiveTime::from_hms_opt(20, 0, 0).unwrap(),
        )
        .unwrap();
        let occ = upsert_scheduled_occurrence(&conn, ReminderOwnerKind::Goal, goal_id, start, due)
            .unwrap();
        let suppressed = mark_suppressed(&conn, occ.id).unwrap();
        assert_eq!(suppressed.state, ReminderOccurrenceState::Suppressed);
    }

    #[test]
    fn five_minute_snooze_updates_same_occurrence() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let todo_id = insert_todo(&conn);
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ =
            upsert_scheduled_occurrence(&conn, ReminderOwnerKind::Todo, todo_id, day, due).unwrap();

        let claimed = claim_due_occurrence(&conn, occ.id, due).unwrap();
        assert_eq!(claimed.state, ReminderOccurrenceState::Active);

        let until = snooze_until(due);
        let until_s = format_local(until);
        let snoozed = set_snoozed_until(&conn, occ.id, until).unwrap();
        assert_eq!(snoozed.state, ReminderOccurrenceState::Snoozed);
        assert_eq!(snoozed.snoozed_until.as_deref(), Some(until_s.as_str()));
        assert_eq!(snoozed.next_fire_at, until_s);

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM reminder_occurrences WHERE todo_id = ?1",
                params![todo_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);

        assert!(claim_due_occurrence(&conn, occ.id, until - Duration::seconds(1)).is_err());
        let reclaimed = claim_due_occurrence(&conn, occ.id, until).unwrap();
        assert_eq!(reclaimed.state, ReminderOccurrenceState::Active);
        assert!(reclaimed.snoozed_until.is_none());
    }

    #[test]
    fn duplicate_claim_while_active_is_rejected() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let todo_id = insert_todo(&conn);
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ =
            upsert_scheduled_occurrence(&conn, ReminderOwnerKind::Todo, todo_id, day, due).unwrap();

        claim_due_occurrence(&conn, occ.id, due).unwrap();
        let err = claim_due_occurrence(&conn, occ.id, due + Duration::minutes(1)).unwrap_err();
        assert!(matches!(err, DbError::Logic(_)));

        mark_dismissed(&conn, occ.id).unwrap();
        assert!(claim_due_occurrence(&conn, occ.id, due + Duration::hours(1)).is_err());
    }

    #[test]
    fn mark_active_helper_sets_state() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let todo_id = insert_todo(&conn);
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ =
            upsert_scheduled_occurrence(&conn, ReminderOwnerKind::Todo, todo_id, day, due).unwrap();
        let active = mark_active(&conn, occ.id).unwrap();
        assert_eq!(active.state, ReminderOccurrenceState::Active);
    }
}
