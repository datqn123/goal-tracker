use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{AppHandle, State};

use crate::autostart;
use crate::commands::error::map_db_error;
use crate::db;
use crate::models::settings::{ReminderSettings, UpdateReminderSettingsInput};

fn settings_with_os_autostart(app: &AppHandle, mut settings: ReminderSettings) -> ReminderSettings {
    settings.autostart_enabled = autostart::read_enabled(app, settings.autostart_enabled);
    settings
}

#[tauri::command]
pub fn get_reminder_settings(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
) -> Result<ReminderSettings, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let settings = db::settings::get_reminder_settings(&conn).map_err(map_db_error)?;
    Ok(settings_with_os_autostart(&app, settings))
}

#[tauri::command]
pub fn set_reminder_settings(
    app: AppHandle,
    state: State<'_, Mutex<Connection>>,
    input: UpdateReminderSettingsInput,
) -> Result<ReminderSettings, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;

    if let Some(v) = input.missed_day_reminder_enabled {
        db::settings::set_bool(&conn, db::settings::KEY_REMINDER, v).map_err(map_db_error)?;
    }

    if let Some(v) = input.autostart_enabled {
        db::settings::set_bool(&conn, db::settings::KEY_AUTOSTART, v).map_err(map_db_error)?;
        autostart::sync(&app, v)?;
    }

    let settings = db::settings::get_reminder_settings(&conn).map_err(map_db_error)?;
    Ok(settings_with_os_autostart(&app, settings))
}
