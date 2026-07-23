use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_notification::NotificationExt;

use crate::commands::error::map_db_error;
use crate::db::{
    dates, settings, todo_assignments, todo_completion_stats, todo_overview, todo_time_logs, todos,
};
use crate::models::todo::{
    AddTodoTimeInput, CreateTodoInput, MoveTodoInput, ScheduleTodoInput, Todo, TodoBoardSnapshot,
    TodoCompletionReport, TodoOverviewReport, TodosChangedPayload, UpdateTodoInput,
};
use crate::overlay;

const SOURCE_BOARD: &str = "board";
const SOURCE_OTHER: &str = "other";

fn with_sync<T>(
    app: &AppHandle,
    conn: &Connection,
    source: &str,
    request_id: Option<String>,
    result: Result<T, crate::db::DbError>,
) -> Result<T, String> {
    let value = result.map_err(map_db_error)?;
    if let Err(err) = overlay::sync_overlay_visibility(app, conn) {
        eprintln!("todo overlay sync failed after mutation: {err}");
    }
    let payload = TodosChangedPayload {
        source: source.to_string(),
        request_id,
    };
    if let Err(err) = app.emit("todos-changed", &payload) {
        eprintln!("todo app refresh failed after mutation: {err}");
    }
    Ok(value)
}

/// Run a board mutate, then observe the kanban snapshot for the local today.
fn mutate_then_snapshot<F, T>(
    conn: &Connection,
    mutate: F,
) -> crate::db::DbResult<TodoBoardSnapshot>
where
    F: FnOnce() -> crate::db::DbResult<T>,
{
    let _ = mutate()?;
    todos::list_kanban_snapshot(conn, dates::local_today())
}

#[tauri::command]
pub fn list_kanban_todos(state: State<'_, Mutex<Connection>>) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todos::list_kanban_snapshot(&conn, dates::local_today()).map_err(map_db_error)
}

#[tauri::command]
pub fn list_overlay_todos(state: State<'_, Mutex<Connection>>) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todo_assignments::list_overlay_todos(&conn).map_err(map_db_error)
}

#[tauri::command]
pub fn move_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    input: MoveTodoInput,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(
        &app,
        &conn,
        SOURCE_BOARD,
        request_id,
        mutate_then_snapshot(&conn, || {
            todos::move_to_status(&conn, input.todo_id, &input.status, &input.ordered_todo_ids)
        }),
    )
}

fn create_for_today(conn: &Connection, input: &CreateTodoInput) -> crate::db::DbResult<Todo> {
    let today = dates::iso(dates::local_today());
    match input.status.as_deref() {
        None | Some("todo") => todo_assignments::create_scheduled(conn, input, &today),
        Some(status) => todo_assignments::create_scheduled_with_status(conn, input, &today, status),
    }
}

#[tauri::command]
pub fn create_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    input: CreateTodoInput,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(
        &app,
        &conn,
        SOURCE_BOARD,
        request_id,
        mutate_then_snapshot(&conn, || create_for_today(&conn, &input)),
    )
}

#[tauri::command]
pub fn update_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
    input: UpdateTodoInput,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    let schedule = input.schedule_date.as_ref().map(|opt| opt.as_deref());
    with_sync(
        &app,
        &conn,
        SOURCE_BOARD,
        request_id,
        mutate_then_snapshot(&conn, || {
            todo_assignments::update_with_schedule(&conn, id, &input, schedule, &today)
        }),
    )
}

#[tauri::command]
pub fn extend_todo_duration(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    todo_id: i64,
    additional_minutes: i64,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(
        &app,
        &conn,
        SOURCE_OTHER,
        request_id,
        mutate_then_snapshot(&conn, || {
            todos::extend_duration(&conn, todo_id, additional_minutes)
        }),
    )
}

#[tauri::command]
pub fn notify_todo_timer_expired(app: AppHandle, title: String) -> Result<(), String> {
    app.notification()
        .builder()
        .title("Hết thời lượng Todo")
        .body(format!("Todo \"{title}\" đã hết thời lượng."))
        .show()
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn delete_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    with_sync(
        &app,
        &conn,
        SOURCE_BOARD,
        request_id,
        mutate_then_snapshot(&conn, || todos::delete_or_soft(&conn, id, &today)),
    )
}

#[tauri::command]
pub fn complete_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let now = chrono::Local::now().to_rfc3339();
    with_sync(
        &app,
        &conn,
        SOURCE_BOARD,
        request_id,
        mutate_then_snapshot(&conn, || todos::complete_flow(&conn, id, &now)),
    )
}

/// Unused by FE board (RQ-09). Kept as stub surface; do not expand reopen behavior.
#[tauri::command]
pub fn reopen_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
) -> Result<Todo, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(
        &app,
        &conn,
        SOURCE_OTHER,
        None,
        todos::reopen_flow(&conn, id),
    )
}

#[tauri::command]
pub fn schedule_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    input: ScheduleTodoInput,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(
        &app,
        &conn,
        SOURCE_BOARD,
        request_id,
        mutate_then_snapshot(&conn, || {
            todo_assignments::schedule(&conn, input.todo_id, &input.schedule_date)
        }),
    )
}

#[tauri::command]
pub fn unschedule_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    todo_id: i64,
    request_id: Option<String>,
) -> Result<TodoBoardSnapshot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    with_sync(
        &app,
        &conn,
        SOURCE_BOARD,
        request_id,
        mutate_then_snapshot(&conn, || {
            todo_assignments::unschedule(&conn, todo_id, &today)
        }),
    )
}

#[tauri::command]
pub fn add_todo_time(
    state: State<'_, Mutex<Connection>>,
    input: AddTodoTimeInput,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    let now = chrono::Local::now().to_rfc3339();
    todo_time_logs::add_duration_with_operation(
        &conn,
        input.todo_id,
        &today,
        input.duration_seconds,
        &now,
        input.operation_id.as_deref(),
    )
        .map_err(map_db_error)
}

#[tauri::command]
pub fn get_todo_overview_report(
    state: State<'_, Mutex<Connection>>,
) -> Result<TodoOverviewReport, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todo_overview::build(&conn, dates::local_today()).map_err(map_db_error)
}

#[tauri::command]
pub fn get_todo_completion_report(
    state: State<'_, Mutex<Connection>>,
) -> Result<TodoCompletionReport, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todo_completion_stats::build(&conn, dates::local_today()).map_err(map_db_error)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPositionDto {
    pub x: i32,
    pub y: i32,
    pub monitor_name: Option<String>,
    pub scale_factor: f64,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPreferencesDto {
    pub pinned: bool,
    pub collapsed: bool,
    pub position: Option<OverlayPositionDto>,
}

fn preferences_dto(prefs: settings::OverlayPreferences) -> OverlayPreferencesDto {
    OverlayPreferencesDto {
        pinned: prefs.pinned,
        collapsed: prefs.collapsed,
        position: prefs.position.map(|p| OverlayPositionDto {
            x: p.x,
            y: p.y,
            monitor_name: p.monitor_name,
            scale_factor: p.scale_factor,
        }),
    }
}

#[tauri::command]
pub fn get_overlay_pinned(state: State<'_, Mutex<Connection>>) -> Result<bool, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    settings::get_overlay_pinned(&conn).map_err(map_db_error)
}

#[tauri::command]
pub fn get_overlay_preferences(
    state: State<'_, Mutex<Connection>>,
) -> Result<OverlayPreferencesDto, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let prefs = settings::get_overlay_preferences(&conn).map_err(map_db_error)?;
    Ok(preferences_dto(prefs))
}

#[tauri::command]
pub fn set_overlay_collapsed(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    collapsed: bool,
    timer_running: Option<bool>,
) -> Result<bool, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let timer_running = timer_running.unwrap_or(false);
    overlay::apply_collapsed_state(&app, &conn, collapsed, timer_running)?;
    Ok(collapsed)
}

#[tauri::command]
pub fn save_overlay_position(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    overlay::save_current_overlay_position(&app, &conn)
}

#[tauri::command]
pub fn set_overlay_pinned(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    pinned: bool,
) -> Result<bool, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let was_pinned = settings::get_overlay_pinned(&conn).map_err(map_db_error)?;
    settings::set_overlay_pinned(&conn, pinned).map_err(map_db_error)?;
    if pinned && !was_pinned {
        if let Err(err) = overlay::restore_overlay_window(&app, &conn) {
            eprintln!("todo overlay restore failed: {err}");
        }
    }
    overlay::sync_overlay_visibility(&app, &conn)?;
    Ok(pinned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema, todos};
    use crate::models::todo::CreateTodoInput;
    use std::path::Path;

    #[test]
    fn move_to_status_rejects_invalid_destination_without_changing_todo() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = todos::insert(
            &conn,
            &CreateTodoInput {
                title: "A".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();

        for invalid_status in ["cancelled", "backlog"] {
            let err = todos::move_to_status(&conn, id, invalid_status, &[id])
                .map_err(map_db_error)
                .unwrap_err();
            assert!(
                err.contains("Trạng thái workflow không hợp lệ"),
                "unexpected error: {err}"
            );
            assert_eq!(todos::get_by_id(&conn, id).unwrap().status, "todo");
        }
    }

    #[test]
    fn create_for_today_uses_scheduled_create_flow() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let created = create_for_today(
            &conn,
            &CreateTodoInput {
                title: "From command".into(),
                notes: None,
                priority: None,
                status: None,
                reminder_enabled: None,
                reminder_time: None,
                estimated_duration_minutes: None,
            },
        )
        .unwrap();

        let today = dates::iso(dates::local_today());
        assert_eq!(created.schedule_date.as_deref(), Some(today.as_str()));
        assert_eq!(created.assignment_state.as_deref(), Some("pending"));
        assert_eq!(created.is_current, Some(true));
        assert!(created.reminder_enabled);
        assert_eq!(
            created.reminder_time.as_deref(),
            Some(crate::models::reminder::DEFAULT_REMINDER_TIME)
        );
    }

    #[test]
    fn mutate_then_snapshot_returns_board_visible_after_create() {
        let conn = open(Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let snapshot = mutate_then_snapshot(&conn, || {
            create_for_today(
                &conn,
                &CreateTodoInput {
                    title: "Snap".into(),
                    notes: None,
                    priority: None,
                    status: None,
                    reminder_enabled: None,
                    reminder_time: None,
                    estimated_duration_minutes: None,
                },
            )
        })
        .unwrap();

        assert_eq!(snapshot.today, dates::iso(dates::local_today()));
        assert_eq!(snapshot.todos.len(), 1);
        assert_eq!(snapshot.todos[0].title, "Snap");
        assert_ne!(snapshot.todos[0].status, "cancelled");
    }
}
