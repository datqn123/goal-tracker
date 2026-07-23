mod autostart;
mod commands;
mod db;
mod models;
mod overlay;
mod reminder_runtime;
mod reminder_startup;
mod tray;

use std::sync::atomic::Ordering;
use std::sync::Mutex;

use tauri::{Manager, RunEvent, WindowEvent};

use commands::daily_logs::{
    delete_daily_log, get_daily_logs, get_daily_logs_range, upsert_daily_log,
};
use commands::goals::{
    create_goal, delete_goal, get_goal, list_goal_summaries, list_goals, update_goal,
};
use commands::reminders::{
    dismiss_reminder, get_goal_reminder, get_todo_reminder, list_active_reminders,
    set_goal_reminder, set_todo_reminder, snooze_reminder,
};
use commands::reports::{
    get_goal_report, get_goal_streak, get_overview_report, get_reading_overview_report,
};
use commands::settings::{get_reminder_settings, set_reminder_settings};
use commands::todos::{
    add_todo_time, complete_todo, create_todo, delete_todo, get_overlay_pinned,
    get_overlay_preferences, get_todo_completion_report, get_todo_overview_report,
    extend_todo_duration, list_kanban_todos, list_overlay_todos, move_todo,
    notify_todo_timer_expired, reopen_todo, save_overlay_position, schedule_todo,
    set_overlay_collapsed, set_overlay_pinned, unschedule_todo, update_todo,
};
use overlay::{hide_todo_overlay, show_todo_overlay};
use reminder_runtime::{ReminderRuntime, ReminderRuntimeState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir().map_err(|err| err.to_string())?;
            std::fs::create_dir_all(&app_data_dir).map_err(|err| err.to_string())?;

            let db_path = app_data_dir.join("goal_tracker.db");
            let conn = db::open(&db_path).map_err(|err| err.to_string())?;
            db::schema::init(&conn).map_err(|err| err.to_string())?;

            {
                let cfg =
                    db::settings::get_reminder_settings(&conn).map_err(|err| err.to_string())?;
                let sync_result = autostart::sync(app.handle(), cfg.autostart_enabled);
                if let Err(err) = sync_result {
                    eprintln!("autostart sync failed: {err}");
                }
                // Order: missed-day check first, then scheduled reminder runtime.
                reminder_startup::run_missed_day_check(app.handle(), &conn);
                if let Err(err) = overlay::restore_overlay_window(app.handle(), &conn) {
                    eprintln!("todo overlay restore failed: {err}");
                }
                if let Err(err) = overlay::sync_overlay_visibility(app.handle(), &conn) {
                    eprintln!("todo overlay sync failed: {err}");
                }
            }

            let runtime = ReminderRuntime::start(app.handle().clone(), db_path.clone());
            app.manage(ReminderRuntimeState(Mutex::new(runtime)));

            tray::setup(app.handle());

            app.manage(Mutex::new(conn));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                match window.label() {
                    // Close control hides only — does not dismiss active occurrences.
                    "reminder-alarm" => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    "main" => {
                        if tray::TRAY_ACTIVE.load(Ordering::SeqCst) {
                            api.prevent_close();
                            let _ = window.hide();
                        }
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_goals,
            list_goal_summaries,
            create_goal,
            get_goal,
            update_goal,
            delete_goal,
            get_daily_logs,
            get_daily_logs_range,
            upsert_daily_log,
            delete_daily_log,
            get_goal_streak,
            get_goal_report,
            get_overview_report,
            get_reading_overview_report,
            get_reminder_settings,
            set_reminder_settings,
            get_todo_reminder,
            set_todo_reminder,
            get_goal_reminder,
            set_goal_reminder,
            list_active_reminders,
            dismiss_reminder,
            snooze_reminder,
            list_kanban_todos,
            list_overlay_todos,
            create_todo,
            extend_todo_duration,
            notify_todo_timer_expired,
            move_todo,
            update_todo,
            delete_todo,
            complete_todo,
            reopen_todo,
            schedule_todo,
            unschedule_todo,
            add_todo_time,
            get_todo_overview_report,
            get_todo_completion_report,
            get_overlay_pinned,
            get_overlay_preferences,
            set_overlay_collapsed,
            save_overlay_position,
            set_overlay_pinned,
            show_todo_overlay,
            hide_todo_overlay,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let RunEvent::Exit = event {
                if let Some(state) = app_handle.try_state::<ReminderRuntimeState>() {
                    state.stop();
                }
            }
        });
}
