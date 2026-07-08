use std::sync::Mutex;

use chrono::Utc;
use rusqlite::Connection;
use tauri::State;

use crate::commands::error::map_db_error;
use crate::db::{overview, reading, reports, streak};
use crate::models::reading::ReadingOverviewReport;
use crate::models::overview::OverviewReport;
use crate::models::report::{GoalReport, StreakInfo};

#[tauri::command]
pub fn get_goal_streak(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
) -> Result<StreakInfo, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let info = streak::get_streak_info(&conn, goal_id, Utc::now().date_naive())
        .map_err(map_db_error)?;
    Ok(StreakInfo {
        current: info.current,
        longest: info.longest,
    })
}

#[tauri::command]
pub fn get_goal_report(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
    year: i32,
    month: u32,
) -> Result<GoalReport, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    reports::build_report(&conn, goal_id, year, month, Utc::now().date_naive())
        .map_err(map_db_error)
}

#[tauri::command]
pub fn get_overview_report(
    state: State<'_, Mutex<Connection>>,
    year: i32,
    month: u32,
) -> Result<OverviewReport, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    overview::build_overview(&conn, Utc::now().date_naive(), year, month).map_err(map_db_error)
}

#[tauri::command]
pub fn get_reading_overview_report(
    state: State<'_, Mutex<Connection>>,
) -> Result<ReadingOverviewReport, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    reading::build_overview(&conn, Utc::now().date_naive()).map_err(map_db_error)
}
