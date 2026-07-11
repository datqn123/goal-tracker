use serde::{Deserialize, Serialize};

use crate::models::report::StreakInfo;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: i64,
    pub title: String,
    pub notes: Option<String>,
    pub status: String,
    pub priority: String,
    pub board_sort_order: i64,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub updated_at: String,
    pub schedule_date: Option<String>,
    pub sort_order: Option<i64>,
    pub assignment_state: Option<String>,
    pub is_current: Option<bool>,
    /// Seconds logged for local today; populated for overlay list only.
    pub today_seconds: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTodoInput {
    pub title: String,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTodoInput {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub priority: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveTodoInput {
    pub todo_id: i64,
    pub status: String,
    pub ordered_todo_ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleTodoInput {
    pub todo_id: i64,
    pub schedule_date: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReorderTodosInput {
    pub schedule_date: String,
    pub todo_ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddTodoTimeInput {
    pub todo_id: i64,
    pub duration_seconds: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoDayStat {
    pub date: String,
    pub scheduled: u32,
    pub completed: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoStatusCounts {
    pub todo: u32,
    pub in_progress: u32,
    pub done: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoOverviewReport {
    pub completed_today: u32,
    pub scheduled_today: u32,
    pub completed_this_week: u32,
    pub completed_this_month: u32,
    pub completed_this_year: u32,
    pub minutes_this_week: i64,
    pub minutes_this_month: i64,
    pub streak: StreakInfo,
    pub daily_completion_week: Vec<TodoDayStat>,
    pub open_total: u32,
    pub in_progress_total: u32,
    pub high_priority_open: u32,
    pub status_counts: TodoStatusCounts,
}
