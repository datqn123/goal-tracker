mod commands;
mod db;
mod models;

use std::sync::Mutex;

use tauri::Manager;

use commands::daily_logs::{delete_daily_log, get_daily_logs, get_daily_logs_range, upsert_daily_log};
use commands::goals::{
    create_goal, delete_goal, get_goal, list_goal_summaries, list_goals, update_goal,
};
use commands::reports::{get_goal_report, get_goal_streak, get_overview_report, get_reading_overview_report};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir().map_err(|err| err.to_string())?;
            std::fs::create_dir_all(&app_data_dir).map_err(|err| err.to_string())?;

            let db_path = app_data_dir.join("goal_tracker.db");
            let conn = db::open(&db_path).map_err(|err| err.to_string())?;
            db::schema::init(&conn).map_err(|err| err.to_string())?;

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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
