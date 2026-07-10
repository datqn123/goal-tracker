use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::{dates, settings, todo_assignments};
use std::sync::Mutex;

pub fn sync_overlay_visibility(app: &AppHandle, conn: &Connection) -> Result<(), String> {
    let pinned = settings::get_overlay_pinned(conn).map_err(|e| e.to_string())?;
    let today = dates::iso(dates::local_today());
    let open = todo_assignments::list_overlay_today(conn, &today).map_err(|e| e.to_string())?;
    let Some(win) = app.get_webview_window("todo-overlay") else {
        // Window may not exist yet during early setup in some contexts
        return Ok(());
    };
    if pinned && !open.is_empty() {
        win.show().map_err(|e| e.to_string())?;
    } else {
        let _ = win.hide();
    }
    let _ = win.emit("todo-overlay-refresh", ());
    Ok(())
}

#[tauri::command]
pub fn show_todo_overlay(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    sync_overlay_visibility(&app, &conn)
}

#[tauri::command]
pub fn hide_todo_overlay(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("todo-overlay") {
        win.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}
