use rusqlite::Connection;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewWindow};

use crate::db::{settings, todo_assignments};

const EXPANDED_SIZE: (f64, f64) = (360.0, 480.0);
const COLLAPSED_SIZE: (f64, f64) = (48.0, 48.0);
const COLLAPSED_RUNNING_SIZE: (f64, f64) = (80.0, 48.0);
const DEFAULT_INSET_LOGICAL: f64 = 24.0;

fn should_show_overlay(pinned: bool, _open_todo_count: usize) -> bool {
    pinned
}

fn overlay_size(collapsed: bool, timer_running: bool) -> (f64, f64) {
    if !collapsed {
        EXPANDED_SIZE
    } else if timer_running {
        COLLAPSED_RUNNING_SIZE
    } else {
        COLLAPSED_SIZE
    }
}

fn rect_wholly_outside_work_area(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    work: &tauri::PhysicalRect<i32, u32>,
) -> bool {
    let right = x.saturating_add(width as i32);
    let bottom = y.saturating_add(height as i32);
    let work_right = work.position.x.saturating_add(work.size.width as i32);
    let work_bottom = work.position.y.saturating_add(work.size.height as i32);
    right <= work.position.x || bottom <= work.position.y || x >= work_right || y >= work_bottom
}

fn default_overlay_position(
    app: &AppHandle,
    width_logical: f64,
    height_logical: f64,
) -> Result<PhysicalPosition<i32>, String> {
    let monitor = app
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Không tìm thấy màn hình chính".to_string())?;
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let inset = (DEFAULT_INSET_LOGICAL * scale).round() as i32;
    let width_px = (width_logical * scale).round() as i32;
    let height_px = (height_logical * scale).round() as i32;
    let x = work.position.x + work.size.width as i32 - width_px - inset;
    let y = work.position.y + work.size.height as i32 - height_px - inset;
    Ok(PhysicalPosition::new(x, y))
}

fn validate_or_default_position(
    app: &AppHandle,
    saved: Option<&settings::OverlayPosition>,
    width_logical: f64,
    height_logical: f64,
) -> Result<PhysicalPosition<i32>, String> {
    let Some(saved) = saved else {
        return default_overlay_position(app, width_logical, height_logical);
    };

    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    if let Some(name) = saved.monitor_name.as_deref() {
        let still_present = monitors
            .iter()
            .any(|m| m.name().map(|n| n.as_str()) == Some(name));
        if !still_present {
            return default_overlay_position(app, width_logical, height_logical);
        }
    }

    let scale = monitors
        .iter()
        .find(|m| {
            let work = m.work_area();
            let right = work.position.x.saturating_add(work.size.width as i32);
            let bottom = work.position.y.saturating_add(work.size.height as i32);
            saved.x >= work.position.x
                && saved.y >= work.position.y
                && saved.x < right
                && saved.y < bottom
        })
        .map(|m| m.scale_factor())
        .or_else(|| {
            monitors
                .iter()
                .find(|m| m.name().map(|n| n.as_str()) == saved.monitor_name.as_deref())
                .map(|m| m.scale_factor())
        })
        .unwrap_or(saved.scale_factor)
        .max(0.1);
    let width_px = (width_logical * scale).round() as u32;
    let height_px = (height_logical * scale).round() as u32;
    let wholly_outside = monitors.iter().all(|m| {
        rect_wholly_outside_work_area(saved.x, saved.y, width_px, height_px, m.work_area())
    });
    if wholly_outside || monitors.is_empty() {
        return default_overlay_position(app, width_logical, height_logical);
    }

    Ok(PhysicalPosition::new(saved.x, saved.y))
}

fn apply_overlay_size(
    win: &WebviewWindow,
    collapsed: bool,
    timer_running: bool,
) -> Result<(), String> {
    let (w, h) = overlay_size(collapsed, timer_running);
    win.set_size(LogicalSize::new(w, h))
        .map_err(|e| e.to_string())
}

pub fn restore_overlay_window(app: &AppHandle, conn: &Connection) -> Result<(), String> {
    let Some(win) = app.get_webview_window("todo-overlay") else {
        return Ok(());
    };
    let prefs = settings::get_overlay_preferences(conn).map_err(|e| e.to_string())?;
    let (width, height) = overlay_size(prefs.collapsed, false);
    apply_overlay_size(&win, prefs.collapsed, false)?;
    let position = validate_or_default_position(app, prefs.position.as_ref(), width, height)?;
    win.set_position(position).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn persist_overlay_position_from_window(
    app: &AppHandle,
    conn: &Connection,
) -> Result<(), String> {
    let Some(win) = app.get_webview_window("todo-overlay") else {
        return Ok(());
    };
    let position = win.outer_position().map_err(|e| e.to_string())?;
    let monitor = win
        .current_monitor()
        .map_err(|e| e.to_string())?
        .or(app.primary_monitor().map_err(|e| e.to_string())?);
    let (monitor_name, scale_factor) = match monitor {
        Some(m) => (m.name().cloned(), m.scale_factor()),
        None => (None, 1.0),
    };
    let saved = settings::OverlayPosition {
        x: position.x,
        y: position.y,
        monitor_name,
        scale_factor,
    };
    settings::set_overlay_position(conn, Some(&saved)).map_err(|e| e.to_string())
}

pub fn apply_collapsed_state(
    app: &AppHandle,
    conn: &Connection,
    collapsed: bool,
    timer_running: bool,
) -> Result<(), String> {
    let Some(win) = app.get_webview_window("todo-overlay") else {
        return Ok(());
    };
    apply_overlay_size(&win, collapsed, timer_running)?;
    settings::set_overlay_collapsed(conn, collapsed).map_err(|e| e.to_string())?;
    let _ = win.emit("todo-overlay-refresh", ());
    Ok(())
}

/// Persist the current overlay outer position. Intended for drag-end only so
/// programmatic `set_position` during restore does not seed coordinates.
pub fn save_current_overlay_position(app: &AppHandle, conn: &Connection) -> Result<(), String> {
    persist_overlay_position_from_window(app, conn)
}

pub fn sync_overlay_visibility(app: &AppHandle, conn: &Connection) -> Result<(), String> {
    let pinned = settings::get_overlay_pinned(conn).map_err(|e| e.to_string())?;
    let open = todo_assignments::list_overlay_todos(conn).map_err(|e| e.to_string())?;
    let Some(win) = app.get_webview_window("todo-overlay") else {
        // Window may not exist yet during early setup in some contexts
        return Ok(());
    };
    if should_show_overlay(pinned, open.len()) {
        if win.is_minimized().unwrap_or(false) {
            let _ = win.unminimize();
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_overlay_is_visible_with_or_without_open_todos() {
        assert!(should_show_overlay(true, 0));
        assert!(should_show_overlay(true, 3));
    }

    #[test]
    fn unpinned_overlay_is_hidden_with_or_without_open_todos() {
        assert!(!should_show_overlay(false, 0));
        assert!(!should_show_overlay(false, 3));
    }

    #[test]
    fn overlay_presentation_uses_fixed_dimensions() {
        assert_eq!(overlay_size(false, false), (360.0, 480.0));
        assert_eq!(overlay_size(true, false), (48.0, 48.0));
        assert_eq!(overlay_size(true, true), (80.0, 48.0));
    }

    #[test]
    fn rect_outside_detection_matches_work_area_edges() {
        let work = tauri::PhysicalRect {
            position: PhysicalPosition::new(0, 0),
            size: tauri::PhysicalSize::new(1920, 1080),
        };
        assert!(rect_wholly_outside_work_area(2000, 100, 48, 48, &work));
        assert!(!rect_wholly_outside_work_area(100, 100, 48, 48, &work));
    }
}
