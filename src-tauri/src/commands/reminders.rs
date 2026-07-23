use std::sync::Mutex;

use chrono::Local;
use rusqlite::Connection;
use tauri::{AppHandle, Emitter, State};

use crate::commands::error::map_db_error;
use crate::db::{goals, reminder_schedule, reminders, todos, DbError};
use crate::models::reminder::{
    validate_goal_reminder, validate_todo_reminder, ReminderEventPayload, ReminderOccurrenceDto,
    ReminderOccurrenceState, ReminderOwnerKind, ReminderSettingDto, SetReminderInput,
};
use crate::reminder_runtime::{item_title_for_occurrence, EVENT_REMINDER_UPDATED};

fn missing_todo() -> String {
    "Không tìm thấy todo".to_string()
}

fn missing_goal() -> String {
    "Không tìm thấy mục tiêu".to_string()
}

fn map_item_error(err: DbError, missing: impl FnOnce() -> String) -> String {
    match err {
        DbError::Sqlite(rusqlite::Error::QueryReturnedNoRows) => missing(),
        other => map_db_error(other),
    }
}

fn emit_updated(app: &AppHandle, payload: &ReminderEventPayload) {
    let _ = app.emit(EVENT_REMINDER_UPDATED, payload);
}

#[tauri::command]
pub fn get_todo_reminder(
    state: State<'_, Mutex<Connection>>,
    todo_id: i64,
) -> Result<ReminderSettingDto, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    todos::get_by_id(&conn, todo_id).map_err(|e| map_item_error(e, missing_todo))?;
    let row = reminders::get_todo_reminder(&conn, todo_id).map_err(map_db_error)?;
    Ok(reminders::setting_to_dto(
        ReminderOwnerKind::Todo,
        todo_id,
        row,
    ))
}

#[tauri::command]
pub fn set_todo_reminder(
    state: State<'_, Mutex<Connection>>,
    todo_id: i64,
    input: SetReminderInput,
) -> Result<ReminderSettingDto, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let todo = todos::get_by_id(&conn, todo_id).map_err(|e| map_item_error(e, missing_todo))?;
    validate_todo_reminder(
        input.enabled,
        &input.reminder_time,
        todo.schedule_date.as_deref(),
    )?;
    reminders::upsert_todo_reminder(&conn, todo_id, input.enabled, &input.reminder_time)
        .map_err(map_db_error)?;
    reminders::sync_todo_occurrence(
        &conn,
        todo_id,
        input.enabled,
        &input.reminder_time,
        todo.schedule_date.as_deref(),
    )
    .map_err(map_db_error)?;
    let row = reminders::get_todo_reminder(&conn, todo_id).map_err(map_db_error)?;
    Ok(reminders::setting_to_dto(
        ReminderOwnerKind::Todo,
        todo_id,
        row,
    ))
}

#[tauri::command]
pub fn get_goal_reminder(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
) -> Result<ReminderSettingDto, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    goals::get_by_id(&conn, goal_id).map_err(|e| map_item_error(e, missing_goal))?;
    let row = reminders::get_goal_reminder(&conn, goal_id).map_err(map_db_error)?;
    Ok(reminders::setting_to_dto(
        ReminderOwnerKind::Goal,
        goal_id,
        row,
    ))
}

#[tauri::command]
pub fn set_goal_reminder(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
    input: SetReminderInput,
) -> Result<ReminderSettingDto, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let goal = goals::get_by_id(&conn, goal_id).map_err(|e| map_item_error(e, missing_goal))?;
    validate_goal_reminder(
        input.enabled,
        &input.reminder_time,
        &goal.start_date,
        &goal.end_date,
    )?;
    reminders::upsert_goal_reminder(&conn, goal_id, input.enabled, &input.reminder_time)
        .map_err(map_db_error)?;
    reminders::sync_goal_occurrence_for_day(
        &conn,
        goal_id,
        input.enabled,
        &input.reminder_time,
        &goal.start_date,
        &goal.end_date,
        crate::db::dates::local_today(),
    )
    .map_err(map_db_error)?;
    let row = reminders::get_goal_reminder(&conn, goal_id).map_err(map_db_error)?;
    Ok(reminders::setting_to_dto(
        ReminderOwnerKind::Goal,
        goal_id,
        row,
    ))
}

/// Active alarm cards for hydrate after window boot / missed early events.
#[tauri::command]
pub fn list_active_reminders(
    state: State<'_, Mutex<Connection>>,
) -> Result<Vec<ReminderEventPayload>, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let rows = reminders::list_active_occurrences(&conn).map_err(map_db_error)?;
    let mut out = Vec::with_capacity(rows.len());
    for occ in rows {
        let title = item_title_for_occurrence(&conn, &occ).unwrap_or_default();
        out.push(ReminderEventPayload::from_occurrence(&occ, title));
    }
    Ok(out)
}

#[tauri::command]
pub fn dismiss_reminder(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    occurrence_id: i64,
) -> Result<(), String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let before = reminders::get_occurrence(&conn, occurrence_id).map_err(map_db_error)?;
    let title = item_title_for_occurrence(&conn, &before).unwrap_or_default();
    let occ = reminder_schedule::mark_dismissed(&conn, occurrence_id).map_err(map_db_error)?;
    emit_updated(&app, &ReminderEventPayload::from_occurrence(&occ, title));
    Ok(())
}

#[tauri::command]
pub fn snooze_reminder(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    occurrence_id: i64,
) -> Result<ReminderOccurrenceDto, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let before = reminders::get_occurrence(&conn, occurrence_id).map_err(map_db_error)?;
    if matches!(
        before.state,
        ReminderOccurrenceState::Dismissed | ReminderOccurrenceState::Suppressed
    ) {
        return Err("Lần nhắc đã kết thúc không thể snooze".to_string());
    }
    let title = item_title_for_occurrence(&conn, &before).unwrap_or_default();
    let until = reminder_schedule::snooze_until(Local::now());
    let occ =
        reminder_schedule::set_snoozed_until(&conn, occurrence_id, until).map_err(map_db_error)?;
    emit_updated(&app, &ReminderEventPayload::from_occurrence(&occ, title));
    Ok(occ)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todo_assignments};
    use crate::models::goal::CreateGoalInput;
    use crate::models::reminder::DEFAULT_REMINDER_TIME;
    use crate::models::todo::CreateTodoInput;
    use chrono::TimeZone;
    use std::path::Path;

    fn mem() -> Connection {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        conn
    }

    fn morning() -> chrono::DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 7, 18, 8, 0, 0)
            .single()
            .unwrap()
    }

    fn insert_todo(conn: &Connection) -> i64 {
        todos::insert(
            conn,
            &CreateTodoInput {
                title: "T".into(),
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
    fn set_todo_reminder_rejects_enabled_without_schedule() {
        let conn = mem();
        let id = insert_todo(&conn);
        let err = validate_todo_reminder(true, "09:00", None).unwrap_err();
        assert!(err.contains("xếp lịch"));
        // DB path still rejects via validate used by command logic
        reminders::upsert_todo_reminder(&conn, id, false, DEFAULT_REMINDER_TIME).unwrap();
        let todo = todos::get_by_id(&conn, id).unwrap();
        assert!(todo.schedule_date.is_none());
        let result = validate_todo_reminder(true, "09:00", todo.schedule_date.as_deref());
        assert!(result.is_err());
    }

    #[test]
    fn set_todo_reminder_persists_and_syncs_occurrence() {
        let conn = mem();
        let id = insert_todo(&conn);
        todo_assignments::schedule(&conn, id, "2026-07-18").unwrap();
        validate_todo_reminder(true, "10:30", Some("2026-07-18")).unwrap();
        reminders::upsert_todo_reminder(&conn, id, true, "10:30").unwrap();
        reminders::sync_todo_occurrence_at(&conn, id, true, "10:30", Some("2026-07-18"), morning())
            .unwrap();
        let row = reminders::get_todo_reminder(&conn, id).unwrap().unwrap();
        assert!(row.enabled);
        assert_eq!(row.reminder_time, "10:30");
        let dto = reminders::setting_to_dto(ReminderOwnerKind::Todo, id, Some(row));
        assert_eq!(dto.owner_id, id);
        assert_eq!(dto.reminder_time, "10:30");
        let occ = reminders::find_occurrence(&conn, ReminderOwnerKind::Todo, id, "2026-07-18")
            .unwrap()
            .unwrap();
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);
    }

    #[test]
    fn set_goal_reminder_rejects_invalid_range() {
        let conn = mem();
        let id = goals::insert(
            &conn,
            &CreateGoalInput {
                title: "G".into(),
                description: None,
                start_date: "2026-07-18".into(),
                end_date: "2026-07-20".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(false),
                reminder_time: None,
            },
        )
        .unwrap();
        let goal = goals::get_by_id(&conn, id).unwrap();
        assert!(validate_goal_reminder(true, "09:00", &goal.end_date, &goal.start_date).is_err());
    }

    #[test]
    fn dismiss_and_snooze_update_occurrence_state() {
        let conn = mem();
        let id = insert_todo(&conn);
        todo_assignments::schedule(&conn, id, "2026-07-18").unwrap();
        reminders::upsert_todo_reminder(&conn, id, true, "09:00").unwrap();
        reminders::sync_todo_occurrence_at(&conn, id, true, "09:00", Some("2026-07-18"), morning())
            .unwrap();
        let occ = reminders::find_occurrence(&conn, ReminderOwnerKind::Todo, id, "2026-07-18")
            .unwrap()
            .unwrap();

        let dismissed = reminder_schedule::mark_dismissed(&conn, occ.id).unwrap();
        assert_eq!(dismissed.state, ReminderOccurrenceState::Dismissed);

        let id2 = insert_todo(&conn);
        todo_assignments::schedule(&conn, id2, "2026-07-18").unwrap();
        reminders::upsert_todo_reminder(&conn, id2, true, "09:00").unwrap();
        reminders::sync_todo_occurrence_at(
            &conn,
            id2,
            true,
            "09:00",
            Some("2026-07-18"),
            morning(),
        )
        .unwrap();
        let occ2 = reminders::find_occurrence(&conn, ReminderOwnerKind::Todo, id2, "2026-07-18")
            .unwrap()
            .unwrap();
        let until = reminder_schedule::snooze_until(Local::now());
        let snoozed = reminder_schedule::set_snoozed_until(&conn, occ2.id, until).unwrap();
        assert_eq!(snoozed.state, ReminderOccurrenceState::Snoozed);
        assert!(snoozed.snoozed_until.is_some());
    }
}
