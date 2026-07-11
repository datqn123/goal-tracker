mod autostart;
mod commands;
mod db;
mod models;
mod overlay;
mod reminder_startup;

use std::sync::Mutex;

use tauri::Manager;

use commands::daily_logs::{
    delete_daily_log, get_daily_logs, get_daily_logs_range, upsert_daily_log,
};
use commands::goals::{
    create_goal, delete_goal, get_goal, list_goal_summaries, list_goals, update_goal,
};
use commands::reports::{
    get_goal_report, get_goal_streak, get_overview_report, get_reading_overview_report,
};
use commands::settings::{get_reminder_settings, set_reminder_settings};
use commands::todos::{
    add_todo_time, cancel_todo, complete_todo, create_todo, delete_todo, get_overlay_pinned,
    get_overlay_preferences, get_todo_overview_report, list_inbox_todos, list_kanban_todos,
    list_overlay_todos, list_todos_for_date, move_todo, reopen_todo, reorder_todos,
    save_overlay_position, schedule_todo, set_overlay_collapsed, set_overlay_pinned,
    unschedule_todo, update_todo,
};
use overlay::{hide_todo_overlay, show_todo_overlay};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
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
                reminder_startup::run_missed_day_check(app.handle(), &conn);
                if let Err(err) = overlay::restore_overlay_window(app.handle(), &conn) {
                    eprintln!("todo overlay restore failed: {err}");
                }
                if let Err(err) = overlay::sync_overlay_visibility(app.handle(), &conn) {
                    eprintln!("todo overlay sync failed: {err}");
                }
            }

            app.manage(Mutex::new(conn));
            Ok(())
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
            list_inbox_todos,
            list_kanban_todos,
            list_overlay_todos,
            list_todos_for_date,
            create_todo,
            move_todo,
            update_todo,
            delete_todo,
            complete_todo,
            reopen_todo,
            cancel_todo,
            schedule_todo,
            unschedule_todo,
            reorder_todos,
            add_todo_time,
            get_todo_overview_report,
            get_overlay_pinned,
            get_overlay_preferences,
            set_overlay_collapsed,
            save_overlay_position,
            set_overlay_pinned,
            show_todo_overlay,
            hide_todo_overlay,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
