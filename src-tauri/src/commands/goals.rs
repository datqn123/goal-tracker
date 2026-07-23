use std::sync::Mutex;

use chrono::Local;
use rusqlite::Connection;
use tauri::State;

use crate::commands::error::map_db_error;
use crate::db::{goals, overview};
use crate::models::goal::{
    to_goal, validate_create_input, validate_update_input, CreateGoalInput, Goal, UpdateGoalInput,
};
use crate::models::overview::GoalSummary;

fn today() -> chrono::NaiveDate {
    Local::now().date_naive()
}

#[tauri::command]
pub fn list_goals(state: State<'_, Mutex<Connection>>) -> Result<Vec<Goal>, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let records = goals::list(&conn).map_err(map_db_error)?;
    let today = today();
    Ok(records.into_iter().map(|r| to_goal(r, today)).collect())
}

#[tauri::command]
pub fn list_goal_summaries(
    state: State<'_, Mutex<Connection>>,
) -> Result<Vec<GoalSummary>, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    overview::list_summaries(&conn, today()).map_err(map_db_error)
}

#[tauri::command]
pub fn get_goal(state: State<'_, Mutex<Connection>>, goal_id: i64) -> Result<Goal, String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    let record = goals::get_by_id(&conn, goal_id).map_err(map_db_error)?;
    Ok(to_goal(record, today()))
}

#[tauri::command]
pub fn create_goal(
    state: State<'_, Mutex<Connection>>,
    input: CreateGoalInput,
) -> Result<Goal, String> {
    validate_create_input(&input)?;
    let conn = state.lock().map_err(|err| err.to_string())?;
    let id = goals::insert(&conn, &input).map_err(map_db_error)?;
    let record = goals::get_by_id(&conn, id).map_err(map_db_error)?;
    Ok(to_goal(record, today()))
}

#[tauri::command]
pub fn update_goal(
    state: State<'_, Mutex<Connection>>,
    goal_id: i64,
    input: UpdateGoalInput,
) -> Result<Goal, String> {
    validate_update_input(&input)?;
    let conn = state.lock().map_err(|err| err.to_string())?;
    overview::update_goal(&conn, goal_id, &input).map_err(map_db_error)?;
    let record = goals::get_by_id(&conn, goal_id).map_err(map_db_error)?;
    Ok(to_goal(record, today()))
}

#[tauri::command]
pub fn delete_goal(state: State<'_, Mutex<Connection>>, goal_id: i64) -> Result<(), String> {
    let conn = state.lock().map_err(|err| err.to_string())?;
    overview::delete_goal(&conn, goal_id).map_err(map_db_error)
}
