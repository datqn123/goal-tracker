use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use chrono::{DateTime, Local};
use rusqlite::{params, Connection, OptionalExtension};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::db::{goals, open, reminder_schedule, reminders, schema, todos, DbResult};
use crate::models::goal::parse_date;
use crate::models::reminder::{ReminderEventPayload, ReminderOccurrence, ReminderOwnerKind};

pub const EVENT_REMINDER_FIRED: &str = "reminder-fired";
pub const EVENT_REMINDER_UPDATED: &str = "reminder-updated";

/// Bounded poll interval for the process-wide reminder worker.
pub const TICK_INTERVAL: Duration = Duration::from_secs(20);

/// Max lateness before a due occurrence is treated as missed (no catch-up per §7.3).
/// Covers a few missed ticks / brief suspension; hours of downtime stay suppressed.
pub const MAX_DELIVERY_LATENESS: Duration = Duration::from_secs(3 * 60);

/// Let alarm-window listeners register before the first due scan.
const STARTUP_LISTEN_GRACE: Duration = Duration::from_secs(2);

static WORKER_ACTIVE: AtomicBool = AtomicBool::new(false);

/// One process-wide background worker that claims due reminders and emits events.
pub struct ReminderRuntime {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    owns_worker: bool,
}

impl ReminderRuntime {
    /// Start the worker. Only one worker may run per process.
    pub fn start<R: Runtime>(app_handle: AppHandle<R>, db_path: PathBuf) -> Self {
        if WORKER_ACTIVE.swap(true, Ordering::SeqCst) {
            // Already running — return a no-op handle that must not stop the real worker.
            return Self {
                stop: Arc::new(AtomicBool::new(true)),
                join: None,
                owns_worker: false,
            };
        }

        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let app = app_handle.clone();

        let join = thread::Builder::new()
            .name("reminder-runtime".into())
            .spawn(move || {
                let Ok(conn) = open(&db_path) else {
                    WORKER_ACTIVE.store(false, Ordering::SeqCst);
                    return;
                };
                let _ = schema::init(&conn);

                // Avoid firing before the alarm window has attached event listeners.
                sleep_interruptible(&stop_flag, STARTUP_LISTEN_GRACE);

                while !stop_flag.load(Ordering::SeqCst) {
                    let now = Local::now();
                    match process_due_tick(&conn, now) {
                        Ok(fired) => {
                            for event in fired {
                                deliver_fire(&app, &event);
                            }
                        }
                        Err(err) => {
                            eprintln!("reminder runtime tick failed: {err}");
                        }
                    }
                    // Closed alarm window keeps occurrences `active` — re-show without
                    // re-notifying so the user can still dismiss/snooze.
                    resurface_active_alarms(&app, &conn);
                    sleep_interruptible(&stop_flag, TICK_INTERVAL);
                }
                WORKER_ACTIVE.store(false, Ordering::SeqCst);
            })
            .ok();

        if join.is_none() {
            WORKER_ACTIVE.store(false, Ordering::SeqCst);
            return Self {
                stop,
                join: None,
                owns_worker: false,
            };
        }

        Self {
            stop,
            join,
            owns_worker: true,
        }
    }

    /// Signal the worker to exit and join the thread.
    pub fn stop(&mut self) {
        if !self.owns_worker {
            return;
        }
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
        WORKER_ACTIVE.store(false, Ordering::SeqCst);
        self.owns_worker = false;
    }

    #[cfg(test)]
    pub fn is_worker_active() -> bool {
        WORKER_ACTIVE.load(Ordering::SeqCst)
    }
}

impl Drop for ReminderRuntime {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Result of claiming/firing one occurrence (testable without Tauri).
#[derive(Debug, Clone)]
pub struct FiredReminder {
    pub occurrence: ReminderOccurrence,
    pub item_title: String,
}

pub fn item_title_for_occurrence(conn: &Connection, occ: &ReminderOccurrence) -> DbResult<String> {
    match occ.owner_kind {
        ReminderOwnerKind::Todo => Ok(todos::get_by_id(conn, occ.owner_id)?.title),
        ReminderOwnerKind::Goal => Ok(goals::get_by_id(conn, occ.owner_id)?.title),
    }
}

fn daily_log_status(conn: &Connection, goal_id: i64, log_date: &str) -> DbResult<Option<String>> {
    conn.query_row(
        "SELECT status FROM daily_logs WHERE goal_id = ?1 AND log_date = ?2",
        params![goal_id, log_date],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

fn revalidate_eligible(conn: &Connection, occ: &ReminderOccurrence, now: DateTime<Local>) -> bool {
    let reminder_date = match parse_date(&occ.reminder_date) {
        Some(d) => d,
        None => return false,
    };

    match occ.owner_kind {
        ReminderOwnerKind::Todo => {
            let Ok(todo) = todos::get_by_id(conn, occ.owner_id) else {
                return false;
            };
            let schedule = todo.schedule_date.as_deref().and_then(parse_date);
            reminder_schedule::eligible_todo(&todo.status, schedule, reminder_date, now)
        }
        ReminderOwnerKind::Goal => {
            let Ok(goal) = goals::get_by_id(conn, occ.owner_id) else {
                return false;
            };
            let (Some(start), Some(end)) =
                (parse_date(&goal.start_date), parse_date(&goal.end_date))
            else {
                return false;
            };
            let log_status = daily_log_status(conn, occ.owner_id, &occ.reminder_date)
                .ok()
                .flatten();
            reminder_schedule::eligible_goal(start, end, reminder_date, log_status.as_deref())
        }
    }
}

fn parse_fire_at(value: &str) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|dt| dt.with_timezone(&Local))
}

/// Whether `next_fire_at` is recent enough to deliver (not a downtime catch-up).
pub fn within_delivery_grace(next_fire_at: DateTime<Local>, now: DateTime<Local>) -> bool {
    if next_fire_at > now {
        return false;
    }
    now.signed_duration_since(next_fire_at)
        .to_std()
        .map(|lag| lag <= MAX_DELIVERY_LATENESS)
        .unwrap_or(false)
}

fn sleep_interruptible(stop: &AtomicBool, total: Duration) {
    let deadline = std::time::Instant::now() + total;
    while std::time::Instant::now() < deadline {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// Query due occurrences, suppress ineligible/missed, claim eligible. Pure DB core for tests.
pub fn process_due_tick(conn: &Connection, now: DateTime<Local>) -> DbResult<Vec<FiredReminder>> {
    // Overnight / long-running: ensure today's Goal occurrences exist before claiming.
    reminders::ensure_today_goal_occurrences(conn, now.date_naive(), now)?;

    let due = reminders::list_due_occurrences(conn, now)?;
    let mut fired = Vec::new();

    for occ in due {
        if !revalidate_eligible(conn, &occ, now) {
            let _ = reminder_schedule::mark_suppressed(conn, occ.id);
            continue;
        }

        let Some(fire_at) = parse_fire_at(&occ.next_fire_at) else {
            let _ = reminder_schedule::mark_suppressed(conn, occ.id);
            continue;
        };
        // Spec §7.3: do not catch up reminders missed while the app was not running.
        if !within_delivery_grace(fire_at, now) {
            let _ = reminder_schedule::mark_suppressed(conn, occ.id);
            continue;
        }

        let claimed = match reminder_schedule::claim_due_occurrence(conn, occ.id, now) {
            Ok(c) => c,
            Err(_) => continue, // already active / race — skip without duplicate fire
        };

        let title = item_title_for_occurrence(conn, &claimed).unwrap_or_else(|_| {
            match claimed.owner_kind {
                ReminderOwnerKind::Todo => "Todo".to_string(),
                ReminderOwnerKind::Goal => "Mục tiêu".to_string(),
            }
        });

        fired.push(FiredReminder {
            occurrence: claimed,
            item_title: title,
        });
    }

    Ok(fired)
}

fn resurface_active_alarms<R: Runtime>(app: &AppHandle<R>, conn: &Connection) {
    let Ok(active) = reminders::list_active_occurrences(conn) else {
        return;
    };
    if active.is_empty() {
        return;
    }
    // Drop ineligible actives quietly so a closed alarm cannot stick forever.
    let now = Local::now();
    let mut any_visible = false;
    for occ in active {
        if revalidate_eligible(conn, &occ, now) {
            any_visible = true;
        } else {
            let _ = reminder_schedule::mark_suppressed(conn, occ.id);
        }
    }
    if any_visible {
        if let Some(window) = app.get_webview_window("reminder-alarm") {
            let _ = window.show();
        }
    }
}

fn notification_body(owner_kind: ReminderOwnerKind, title: &str) -> String {
    match owner_kind {
        ReminderOwnerKind::Todo => format!("Todo: {title}"),
        ReminderOwnerKind::Goal => format!("Mục tiêu: {title}"),
    }
}

fn deliver_fire<R: Runtime>(app: &AppHandle<R>, event: &FiredReminder) {
    let payload = ReminderEventPayload::from_occurrence(&event.occurrence, &event.item_title);
    let body = notification_body(event.occurrence.owner_kind, &event.item_title);
    let _ = app
        .notification()
        .builder()
        .title("Goal Tracker")
        .body(body)
        .show();

    // `reminder-alarm` is pre-declared in tauri.conf.json (always exists at runtime).
    // Show before emit so the occurrence is not lost behind a hidden window; do not
    // focus `main`.
    if let Some(window) = app.get_webview_window("reminder-alarm") {
        let _ = window.show();
    }
    let _ = app.emit(EVENT_REMINDER_FIRED, &payload);
}

/// Managed wrapper so `lib.rs` can stop the worker on exit.
pub struct ReminderRuntimeState(pub Mutex<ReminderRuntime>);

impl ReminderRuntimeState {
    pub fn stop(&self) {
        if let Ok(mut rt) = self.0.lock() {
            rt.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::todo_assignments;
    use crate::models::goal::CreateGoalInput;
    use crate::models::reminder::ReminderOccurrenceState;
    use crate::models::todo::CreateTodoInput;
    use chrono::{NaiveDate, NaiveTime, TimeZone};
    use std::path::Path;

    fn test_conn() -> Connection {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        conn
    }

    fn fixed_local(date: NaiveDate, hour: u32, min: u32) -> DateTime<Local> {
        let t = NaiveTime::from_hms_opt(hour, min, 0).unwrap();
        Local
            .from_local_datetime(&date.and_time(t))
            .single()
            .unwrap()
    }

    fn insert_todo(conn: &Connection, title: &str) -> i64 {
        todos::insert(
            conn,
            &CreateTodoInput {
                title: title.into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: Some(false),
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn worker_active_flag_starts_once() {
        assert!(!ReminderRuntime::is_worker_active());
        // Simulate exclusive start without spawning Tauri.
        assert!(!WORKER_ACTIVE.swap(true, Ordering::SeqCst));
        assert!(WORKER_ACTIVE.swap(true, Ordering::SeqCst));
        WORKER_ACTIVE.store(false, Ordering::SeqCst);
        assert!(!ReminderRuntime::is_worker_active());
    }

    #[test]
    fn process_due_tick_emits_once_and_blocks_duplicate() {
        let conn = test_conn();
        let todo_id = insert_todo(&conn, "Viết báo cáo");
        todo_assignments::schedule(&conn, todo_id, "2026-07-18").unwrap();
        reminders::upsert_todo_reminder(&conn, todo_id, true, "09:00").unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            todo_id,
            day,
            due,
        )
        .unwrap();

        let now = fixed_local(day, 9, 1);
        let first = process_due_tick(&conn, now).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].item_title, "Viết báo cáo");
        assert_eq!(first[0].occurrence.state, ReminderOccurrenceState::Active);

        let second = process_due_tick(&conn, now).unwrap();
        assert!(second.is_empty(), "active occurrence must not re-fire");
    }

    #[test]
    fn process_due_tick_suppresses_completed_todo() {
        let conn = test_conn();
        let todo_id = insert_todo(&conn, "Done item");
        todo_assignments::schedule(&conn, todo_id, "2026-07-18").unwrap();
        reminders::upsert_todo_reminder(&conn, todo_id, true, "09:00").unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            todo_id,
            day,
            due,
        )
        .unwrap();

        // Mark todo done without going through full complete flow.
        conn.execute(
            "UPDATE todos SET status = 'done', updated_at = ?1 WHERE id = ?2",
            params!["2026-07-18T10:00:00+07:00", todo_id],
        )
        .unwrap();

        let now = fixed_local(day, 9, 5);
        let fired = process_due_tick(&conn, now).unwrap();
        assert!(fired.is_empty());
        let after = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(after.state, ReminderOccurrenceState::Suppressed);
    }

    #[test]
    fn process_due_tick_suppresses_goal_with_done_log() {
        let conn = test_conn();
        let goal_id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "Đọc sách".into(),
                description: None,
                start_date: "2026-07-18".into(),
                end_date: "2026-07-20".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
            },
        )
        .unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        // Force next_fire_at into the past relative to our fixed `now`.
        let due = fixed_local(day, 8, 0);
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            day,
            due,
        )
        .unwrap();

        use crate::models::daily_log::UpsertDailyLogInput;
        crate::db::daily_logs::upsert(
            &conn,
            &UpsertDailyLogInput {
                goal_id,
                log_date: "2026-07-18".into(),
                status: "done".into(),
                note: None,
                duration_minutes: None,
            },
        )
        .unwrap();

        let now = fixed_local(day, 9, 5);
        let fired = process_due_tick(&conn, now).unwrap();
        assert!(fired.is_empty());
        let after = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(after.state, ReminderOccurrenceState::Suppressed);
    }

    #[test]
    fn process_due_tick_ensures_today_goal_occurrence_before_claim() {
        let conn = test_conn();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let goal_id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "Overnight goal".into(),
                description: None,
                start_date: "2026-07-18".into(),
                end_date: "2026-07-20".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
            },
        )
        .unwrap();
        // Clear any create-time occurrence to simulate day rollover gap.
        conn.execute(
            "DELETE FROM reminder_occurrences WHERE goal_id = ?1",
            params![goal_id],
        )
        .unwrap();

        let now = fixed_local(day, 9, 5);
        let fired = process_due_tick(&conn, now).unwrap();
        // Due is 09:00 and now is 09:05 — but ensure_today must not schedule past due.
        assert!(fired.is_empty());
        assert!(
            reminders::find_occurrence(&conn, ReminderOwnerKind::Goal, goal_id, "2026-07-18")
                .unwrap()
                .is_none()
        );

        // Before due: ensure creates scheduled; tick does not fire yet.
        conn.execute(
            "DELETE FROM reminder_occurrences WHERE goal_id = ?1",
            params![goal_id],
        )
        .unwrap();
        let before = fixed_local(day, 8, 0);
        let fired_early = process_due_tick(&conn, before).unwrap();
        assert!(fired_early.is_empty());
        let occ = reminders::find_occurrence(&conn, ReminderOwnerKind::Goal, goal_id, "2026-07-18")
            .unwrap()
            .expect("scheduled for later today");
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);
    }

    #[test]
    fn dismiss_and_snooze_helpers_match_command_path() {
        let conn = test_conn();
        let todo_id = insert_todo(&conn, "Snooze me");
        todo_assignments::schedule(&conn, todo_id, "2026-07-18").unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = reminder_schedule::todo_due_at(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            todo_id,
            day,
            due,
        )
        .unwrap();

        let now = fixed_local(day, 9, 1);
        let fired = process_due_tick(&conn, now).unwrap();
        assert_eq!(fired.len(), 1);

        let dismissed = reminder_schedule::mark_dismissed(&conn, occ.id).unwrap();
        assert_eq!(dismissed.state, ReminderOccurrenceState::Dismissed);

        let occ2 = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            todo_id,
            day,
            due,
        )
        .unwrap();
        // upsert resets to scheduled — claim then snooze
        let claimed = reminder_schedule::claim_due_occurrence(&conn, occ2.id, now).unwrap();
        let until = reminder_schedule::snooze_until(now);
        let snoozed = reminder_schedule::set_snoozed_until(&conn, claimed.id, until).unwrap();
        assert_eq!(snoozed.state, ReminderOccurrenceState::Snoozed);

        // Not due again until snooze expires
        let mid = now + chrono::Duration::minutes(2);
        assert!(process_due_tick(&conn, mid).unwrap().is_empty());

        let after = reminder_schedule::snooze_until(now) + chrono::Duration::seconds(1);
        let refire = process_due_tick(&conn, after).unwrap();
        assert_eq!(refire.len(), 1);
    }

    #[test]
    fn ensure_today_does_not_suppress_scheduled_when_due_has_passed() {
        let conn = test_conn();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let goal_id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "On-time goal".into(),
                description: None,
                start_date: "2026-07-18".into(),
                end_date: "2026-07-20".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
            },
        )
        .unwrap();
        let due = fixed_local(day, 9, 0);
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Goal,
            goal_id,
            day,
            due,
        )
        .unwrap();
        let now = fixed_local(day, 9, 1);
        reminders::ensure_today_goal_occurrences(&conn, day, now).unwrap();
        let after = reminders::get_occurrence(&conn, occ.id).unwrap();
        assert_eq!(after.state, ReminderOccurrenceState::Scheduled);

        let fired = process_due_tick(&conn, now).unwrap();
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].occurrence.id, occ.id);
    }

    #[test]
    fn process_due_tick_suppresses_stale_missed_without_catch_up() {
        let conn = test_conn();
        let todo_id = insert_todo(&conn, "Missed while offline");
        todo_assignments::schedule(&conn, todo_id, "2026-07-18").unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = fixed_local(day, 9, 0);
        let occ = reminder_schedule::upsert_scheduled_occurrence(
            &conn,
            ReminderOwnerKind::Todo,
            todo_id,
            day,
            due,
        )
        .unwrap();

        // App reopened hours later — §7.3: no catch-up notification.
        let now = fixed_local(day, 12, 0);
        let fired = process_due_tick(&conn, now).unwrap();
        assert!(fired.is_empty());
        assert_eq!(
            reminders::get_occurrence(&conn, occ.id).unwrap().state,
            ReminderOccurrenceState::Suppressed
        );
    }

    #[test]
    fn within_delivery_grace_bounds() {
        let day = NaiveDate::from_ymd_opt(2026, 7, 18).unwrap();
        let due = fixed_local(day, 9, 0);
        assert!(within_delivery_grace(due, fixed_local(day, 9, 2)));
        assert!(!within_delivery_grace(due, fixed_local(day, 9, 4)));
        assert!(!within_delivery_grace(due, fixed_local(day, 8, 59)));
    }
}
