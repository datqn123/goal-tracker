use chrono::Utc;
use rusqlite::Connection;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::db::{reminders, settings};
use crate::models::settings::ReminderSettings;

pub fn should_send(cfg: &ReminderSettings, today_iso: &str, missed_len: usize) -> bool {
    if !cfg.missed_day_reminder_enabled {
        return false;
    }
    if cfg.last_missed_reminder_date.as_deref() == Some(today_iso) {
        return false;
    }
    missed_len > 0
}

pub fn run_missed_day_check<R: Runtime>(app: &AppHandle<R>, conn: &Connection) {
    let today = Utc::now().date_naive();
    let today_iso = today.format("%Y-%m-%d").to_string();
    let Ok(cfg) = settings::get_reminder_settings(conn) else {
        return;
    };
    let Ok(missed) = reminders::list_missed_yesterday(conn, today) else {
        return;
    };
    if !should_send(&cfg, &today_iso, missed.len()) {
        return;
    }

    let body = reminders::toast_body(&missed);
    let shown = app
        .notification()
        .builder()
        .title("Goal Tracker")
        .body(body)
        .show();

    if shown.is_ok() {
        let _ = settings::set_last_reminder_date(conn, &today_iso);
    }

    // Desktop notification click is not reliably available via the plugin.
    // Best-effort: bring the main window forward when we remind the user.
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(enabled: bool, last: Option<&str>) -> ReminderSettings {
        ReminderSettings {
            missed_day_reminder_enabled: enabled,
            autostart_enabled: true,
            last_missed_reminder_date: last.map(str::to_string),
        }
    }

    #[test]
    fn should_send_respects_toggle_dedup_and_empty() {
        assert!(!should_send(&cfg(false, None), "2026-07-09", 1));
        assert!(!should_send(
            &cfg(true, Some("2026-07-09")),
            "2026-07-09",
            1
        ));
        assert!(!should_send(&cfg(true, None), "2026-07-09", 0));
        assert!(should_send(&cfg(true, None), "2026-07-09", 2));
        assert!(should_send(&cfg(true, Some("2026-07-08")), "2026-07-09", 1));
    }
}
