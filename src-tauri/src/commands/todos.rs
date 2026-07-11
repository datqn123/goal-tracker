use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{AppHandle, State};

use crate::commands::error::map_db_error;
use crate::db::{dates, settings, todo_assignments, todo_overview, todo_time_logs, todos};
use crate::models::todo::{
    AddTodoTimeInput, CreateTodoInput, MoveTodoInput, ReorderTodosInput, ScheduleTodoInput, Todo,
    TodoOverviewReport, UpdateTodoInput,
};
use crate::overlay;

fn with_sync<T>(
    app: &AppHandle,
    conn: &Connection,
    result: Result<T, crate::db::DbError>,
) -> Result<T, String> {
    let value = result.map_err(map_db_error)?;
    if let Err(err) = overlay::sync_overlay_visibility(app, conn) {
        eprintln!("todo overlay sync failed after mutation: {err}");
    }
    Ok(value)
}

#[tauri::command]
pub fn list_inbox_todos(state: State<'_, Mutex<Connection>>) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todos::list_inbox(&conn).map_err(map_db_error)
}

#[tauri::command]
pub fn list_kanban_todos(state: State<'_, Mutex<Connection>>) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todos::list_kanban(&conn).map_err(map_db_error)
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
) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(
        &app,
        &conn,
        todos::move_to_status(&conn, input.todo_id, &input.status, &input.ordered_todo_ids),
    )
}

#[tauri::command]
pub fn list_todos_for_date(
    state: State<'_, Mutex<Connection>>,
    date: String,
    open_only: bool,
) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    if open_only {
        todo_assignments::list_overlay_today(&conn, &date).map_err(map_db_error)
    } else {
        todo_assignments::list_for_board_date(&conn, &date).map_err(map_db_error)
    }
}

#[tauri::command]
pub fn create_todo(
    state: State<'_, Mutex<Connection>>,
    input: CreateTodoInput,
) -> Result<Todo, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let id = todos::insert(&conn, &input).map_err(map_db_error)?;
    todos::get_by_id(&conn, id).map_err(map_db_error)
}

#[tauri::command]
pub fn update_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
    input: UpdateTodoInput,
) -> Result<Todo, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(&app, &conn, todos::update_title_notes(&conn, id, &input))
}

#[tauri::command]
pub fn delete_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    with_sync(&app, &conn, todos::delete_or_soft(&conn, id, &today))
}

#[tauri::command]
pub fn complete_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
) -> Result<Todo, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let now = chrono::Local::now().to_rfc3339();
    with_sync(&app, &conn, todos::complete_flow(&conn, id, &now))
}

#[tauri::command]
pub fn reopen_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
) -> Result<Todo, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(&app, &conn, todos::reopen_flow(&conn, id))
}

#[tauri::command]
pub fn cancel_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    id: i64,
) -> Result<Todo, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    with_sync(&app, &conn, todos::cancel_flow(&conn, id, &today))
}

#[tauri::command]
pub fn schedule_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    input: ScheduleTodoInput,
) -> Result<Todo, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(
        &app,
        &conn,
        todo_assignments::schedule(&conn, input.todo_id, &input.schedule_date),
    )
}

#[tauri::command]
pub fn unschedule_todo(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    todo_id: i64,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    with_sync(&app, &conn, todo_assignments::unschedule(&conn, todo_id))
}

#[tauri::command]
pub fn reorder_todos(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    input: ReorderTodosInput,
) -> Result<Vec<Todo>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todo_assignments::reorder(&conn, &input.schedule_date, &input.todo_ids)
        .map_err(map_db_error)?;
    let list =
        todo_assignments::list_for_board_date(&conn, &input.schedule_date).map_err(map_db_error)?;
    overlay::sync_overlay_visibility(&app, &conn)?;
    Ok(list)
}

#[tauri::command]
pub fn add_todo_time(
    state: State<'_, Mutex<Connection>>,
    input: AddTodoTimeInput,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    let now = chrono::Local::now().to_rfc3339();
    todo_time_logs::add_duration(&conn, input.todo_id, &today, input.duration_seconds, &now)
        .map_err(map_db_error)
}

#[tauri::command]
pub fn get_todo_overview_report(
    state: State<'_, Mutex<Connection>>,
) -> Result<TodoOverviewReport, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    todo_overview::build(&conn, dates::local_today()).map_err(map_db_error)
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
) -> Result<bool, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    overlay::apply_collapsed_state(&app, &conn, collapsed)?;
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
}
