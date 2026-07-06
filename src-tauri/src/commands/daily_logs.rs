use std::sync::Mutex;

use rusqlite::Connection;
use tauri::State;

use crate::commands::error::map_db_error;
use crate::db::daily_logs as db_logs;
use crate::db::goals;
use crate::models::daily_log::{validate_upsert_input, DailyLog, UpsertDailyLogInput};
use crate::models::goal::parse_date;

fn validate_log_in_goal_range(
    conn: &Connection,
    input: &UpsertDailyLogInput,
) -> Result<(), String> {
    let goal = goals::get_by_id(conn, input.goal_id).map_err(map_db_error)?;
    let log_date = parse_date(&input.log_date).ok_or_else(|| "Ngày không hợp lệ".to_string())?;
    let start = parse_date(&goal.start_date).ok_or_else(|| "Mục tiêu không hợp lệ".to_string())?;
    let end = parse_date(&goal.end_date).ok_or_else(|| "Mục tiêu không hợp lệ".to_string())?;

    if log_date < start || log_date > end {
        return Err("Ngày log nằm ngoài khoảng thời gian mục tiêu".to_string());
    }

    Ok(())
}

#[tauri::command]
pub fn get_daily_logs_range(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
    from_date: String,
    to_date: String,
) -> Result<Vec<DailyLog>, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    goals::get_by_id(&conn, goal_id).map_err(map_db_error)?;
    db_logs::get_for_range(&conn, goal_id, &from_date, &to_date).map_err(map_db_error)
}

#[tauri::command]
pub fn get_daily_logs(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
    year: i32,
    month: u32,
) -> Result<Vec<DailyLog>, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    goals::get_by_id(&conn, goal_id).map_err(map_db_error)?;
    db_logs::get_for_month(&conn, goal_id, year, month).map_err(map_db_error)
}

#[tauri::command]
pub fn upsert_daily_log(
    state: State<'_, Mutex<Connection>>,
    input: UpsertDailyLogInput,
) -> Result<DailyLog, String> {
    validate_upsert_input(&input)?;
    let conn = state.lock().map_err(|err| err.to_string())?;
    validate_log_in_goal_range(&conn, &input)?;
    db_logs::upsert(&conn, &input).map_err(map_db_error)
}

#[tauri::command]
pub fn delete_daily_log(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
    log_date: String,
) -> Result<(), String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    goals::get_by_id(&conn, goal_id).map_err(map_db_error)?;
    db_logs::delete(&conn, goal_id, &log_date).map_err(map_db_error)
}
